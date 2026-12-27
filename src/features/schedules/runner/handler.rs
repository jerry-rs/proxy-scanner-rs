use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::error::{AppError, AppResult};
use crate::extractor::{AuthUser, ValidatedJson};
use crate::features::schedules::runner::dto::{
    ScheduleRunnerResponse, UpdateScheduleRunnerRequest,
};
use crate::features::schedules::runner::RunnerRegistry;
use crate::features::schedules::runner::repo::{self, UpdateScheduleRunnerConfig};
use crate::models::{ScheduleRunner, ScheduleTask};
use crate::state::AppState;

/// `GET /api/v1/scheduled-tasks/runners`
pub async fn list(
    _auth: AuthUser,
    State(mut db): State<toasty::Db>,
    State(registry): State<RunnerRegistry>,
) -> AppResult<Json<Vec<ScheduleRunnerResponse>>> {
    let runners = repo::list_runners(&db).await?;
    let tasks = ScheduleTask::all().exec(&mut db).await?;

    let mut counts: HashMap<i64, usize> = HashMap::new();
    for task in tasks {
        *counts.entry(task.runner_id).or_insert(0) += 1;
    }

    let items = runners
        .into_iter()
        .map(|runner| {
            let available = registry.contains(&runner.runner_key);
            let task_count = counts.get(&runner.id).copied().unwrap_or(0);
            ScheduleRunnerResponse::from_model(runner, available, task_count)
        })
        .collect();

    Ok(Json(items))
}

/// `GET /api/v1/scheduled-tasks/runners/{id}`
pub async fn get_one(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(db): State<toasty::Db>,
    State(registry): State<RunnerRegistry>,
) -> AppResult<Json<ScheduleRunnerResponse>> {
    let runner = repo::find_runner_by_id(&db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("运行函数 id={id} 不存在")))?;

    Ok(Json(build_runner_response(&db, &registry, runner).await?))
}

/// `PATCH /api/v1/scheduled-tasks/runners/{id}`
pub async fn update(
    auth: AuthUser,
    Path(id): Path<i64>,
    State(state): State<AppState>,
    ValidatedJson(payload): ValidatedJson<UpdateScheduleRunnerRequest>,
) -> AppResult<Json<ScheduleRunnerResponse>> {
    let patch = UpdateScheduleRunnerConfig {
        name: payload.name.map(|raw| raw.trim().to_string()),
        description: payload.description.map(|raw| raw.trim().to_string()),
        enabled: payload.enabled,
    };

    let updated = repo::update_runner(&state.db, id, patch)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("运行函数 id={id} 不存在")))?;

    // 启用状态可能变更，立即唤醒调度器重新评估已绑定任务
    state.scheduler_notify.notify_one();

    tracing::info!(
        runner_id = updated.id,
        runner_key = %updated.runner_key,
        enabled = updated.enabled,
        updated_by = %auth.username,
        "schedule runner updated"
    );

    Ok(Json(
        build_runner_response(&state.db, &state.runner_registry, updated).await?,
    ))
}

/// `DELETE /api/v1/scheduled-tasks/runners/{id}`
/// 仅允许删除运行时已注销且未被任何定时任务绑定的历史孤立运行函数记录。
pub async fn delete(
    auth: AuthUser,
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> AppResult<StatusCode> {
    let existing = repo::find_runner_by_id(&state.db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("运行函数 id={id} 不存在")))?;

    if state.runner_registry.contains(&existing.runner_key) {
        return Err(AppError::Conflict(format!(
            "运行函数 '{}' 仍在运行时注册，无法删除（如需暂停请将其禁用）",
            existing.runner_key
        )));
    }

    let mut reader = state.db.clone();
    let bound_task = ScheduleTask::all()
        .filter(ScheduleTask::fields().runner_id().eq(id))
        .first()
        .exec(&mut reader)
        .await?;
    if bound_task.is_some() {
        return Err(AppError::Conflict(format!(
            "运行函数 '{}' 仍被定时任务引用，请先解绑或删除关联任务",
            existing.runner_key
        )));
    }

    repo::delete_runner(&state.db, id).await?;

    tracing::info!(
        runner_id = id,
        runner_key = %existing.runner_key,
        deleted_by = %auth.username,
        "orphan schedule runner deleted"
    );

    Ok(StatusCode::NO_CONTENT)
}

async fn build_runner_response(
    db: &toasty::Db,
    registry: &RunnerRegistry,
    runner: ScheduleRunner,
) -> toasty::Result<ScheduleRunnerResponse> {
    let mut reader = db.clone();
    let task_count = ScheduleTask::all()
        .filter(ScheduleTask::fields().runner_id().eq(runner.id))
        .exec(&mut reader)
        .await?
        .len();
    let available = registry.contains(&runner.runner_key);
    Ok(ScheduleRunnerResponse::from_model(
        runner, available, task_count,
    ))
}

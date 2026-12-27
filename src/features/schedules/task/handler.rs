use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::db::retry_on_conflict;
use crate::error::{AppError, AppResult, is_unique_violation};
use crate::extractor::{AuthUser, ValidatedJson};
use crate::features::schedules::runner::RunnerRegistry;
use crate::features::schedules::runner::repo as runner_repo;
use crate::features::schedules::task::dto::{
    CreateScheduledTaskRequest, DEFAULT_INTERVAL_SECS, ScheduledTaskResponse,
    TriggerScheduledTaskResponse, UpdateScheduledTaskRequest, normalize_key_identifier,
};
use crate::features::schedules::task::repo::{
    self, CreateScheduleTaskConfig, UpdateScheduleTaskConfig,
};
use crate::features::schedules::trigger_manual_run;
use crate::models::schedule_task::ScheduleType;
use crate::models::{ScheduleRunner, ScheduleTask};
use crate::state::{AppState, RunningScheduledTasks};

/// `GET /api/v1/scheduled-tasks`
pub async fn list(
    _auth: AuthUser,
    State(mut db): State<toasty::Db>,
    State(running_tasks): State<RunningScheduledTasks>,
    State(registry): State<RunnerRegistry>,
) -> AppResult<Json<Vec<ScheduledTaskResponse>>> {
    let tasks = ScheduleTask::all()
        .order_by(ScheduleTask::fields().id().asc())
        .exec(&mut db)
        .await?;
    let runners_by_id: HashMap<i64, ScheduleRunner> = runner_repo::list_runners(&db)
        .await?
        .into_iter()
        .map(|r| (r.id, r))
        .collect();

    let items = tasks
        .into_iter()
        .map(|task| {
            let is_running = running_tasks.is_running(task.id);
            let runner = runners_by_id.get(&task.runner_id);
            let runner_available = runner.is_some_and(|r| registry.contains(&r.runner_key));
            ScheduledTaskResponse::from_model(task, runner, is_running, runner_available)
        })
        .collect();

    Ok(Json(items))
}

/// `GET /api/v1/scheduled-tasks/{id}`
pub async fn get_one(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(mut db): State<toasty::Db>,
    State(running_tasks): State<RunningScheduledTasks>,
    State(registry): State<RunnerRegistry>,
) -> AppResult<Json<ScheduledTaskResponse>> {
    let task = ScheduleTask::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("定时任务 id={id} 不存在")))?;

    let runner = runner_repo::find_runner_by_id(&db, task.runner_id).await?;
    let is_running = running_tasks.is_running(task.id);
    let runner_available = runner
        .as_ref()
        .is_some_and(|r| registry.contains(&r.runner_key));
    Ok(Json(ScheduledTaskResponse::from_model(
        task,
        runner.as_ref(),
        is_running,
        runner_available,
    )))
}

/// `POST /api/v1/scheduled-tasks`
pub async fn create(
    auth: AuthUser,
    State(state): State<AppState>,
    ValidatedJson(payload): ValidatedJson<CreateScheduledTaskRequest>,
) -> AppResult<(StatusCode, Json<ScheduledTaskResponse>)> {
    let runner = resolve_usable_runner(
        &state.db,
        &state.runner_registry,
        payload.runner_id,
        payload.runner_key.as_deref(),
    )
    .await?;

    let name = payload.name.trim().to_string();
    let description = payload
        .description
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let enabled = payload.enabled.unwrap_or(true);
    let schedule_type = payload.schedule_type.unwrap_or(ScheduleType::FixedDelay);
    let interval_secs = payload.interval_secs.unwrap_or(DEFAULT_INTERVAL_SECS);

    let created = repo::create_task(
        &state.db,
        CreateScheduleTaskConfig {
            runner_id: runner.id,
            name: name.clone(),
            description,
            enabled,
            schedule_type,
            interval_secs,
            cron_expr: payload.cron_expr,
        },
    )
    .await
    .map_err(|err| match err {
        AppError::Database(db_err) if is_unique_violation(&db_err) => {
            AppError::Conflict(format!("定时任务「{name}」已存在"))
        }
        other => other,
    })?;

    state.task_backoffs.clear(created.id);
    state.scheduler_notify.notify_one();

    let runner_available = state.runner_registry.contains(&runner.runner_key);
    tracing::info!(
        task_id = created.id,
        task_name = %created.name,
        runner_id = runner.id,
        runner_key = %runner.runner_key,
        enabled = created.enabled,
        schedule_type = ?created.schedule_type,
        interval_secs = created.interval_secs,
        cron_expr = ?created.cron_expr,
        created_by = %auth.username,
        "scheduled task created"
    );

    Ok((
        StatusCode::CREATED,
        Json(ScheduledTaskResponse::from_model(
            created,
            Some(&runner),
            false,
            runner_available,
        )),
    ))
}

/// `PATCH /api/v1/scheduled-tasks/{id}`
pub async fn update(
    auth: AuthUser,
    Path(id): Path<i64>,
    State(state): State<AppState>,
    ValidatedJson(payload): ValidatedJson<UpdateScheduledTaskRequest>,
) -> AppResult<Json<ScheduledTaskResponse>> {
    let resolved_runner = if payload.runner_id.is_some() || payload.runner_key.is_some() {
        Some(
            resolve_usable_runner(
                &state.db,
                &state.runner_registry,
                payload.runner_id,
                payload.runner_key.as_deref(),
            )
            .await?,
        )
    } else {
        None
    };

    let next_name = payload.name.map(|raw| raw.trim().to_string());
    let conflict_name = next_name.clone();
    let patch = UpdateScheduleTaskConfig {
        runner_id: resolved_runner.as_ref().map(|r| r.id),
        name: next_name,
        description: payload.description.map(|raw| raw.trim().to_string()),
        enabled: payload.enabled,
        schedule_type: payload.schedule_type,
        interval_secs: payload.interval_secs,
        cron_expr: payload.cron_expr,
    };

    let updated = repo::update_task(&state.db, id, patch)
        .await
        .map_err(|err| match err {
            AppError::Database(db_err) if is_unique_violation(&db_err) => AppError::Conflict(
                format!("定时任务「{}」已存在", conflict_name.as_deref().unwrap_or("")),
            ),
            other => other,
        })?
        .ok_or_else(|| AppError::NotFound(format!("定时任务 id={id} 不存在")))?;

    state.task_backoffs.clear(updated.id);
    state.scheduler_notify.notify_one();

    let runner = match resolved_runner {
        Some(r) => Some(r),
        None => runner_repo::find_runner_by_id(&state.db, updated.runner_id).await?,
    };
    let is_running = state.running_tasks.is_running(updated.id);
    let runner_available = runner
        .as_ref()
        .is_some_and(|r| state.runner_registry.contains(&r.runner_key));

    tracing::info!(
        task_id = id,
        task_name = %updated.name,
        runner_id = updated.runner_id,
        runner_key = runner.as_ref().map(|r| r.runner_key.as_str()).unwrap_or(""),
        enabled = updated.enabled,
        schedule_type = ?updated.schedule_type,
        interval_secs = updated.interval_secs,
        cron_expr = ?updated.cron_expr,
        updated_by = %auth.username,
        "scheduled task configuration updated"
    );

    Ok(Json(ScheduledTaskResponse::from_model(
        updated,
        runner.as_ref(),
        is_running,
        runner_available,
    )))
}

/// `DELETE /api/v1/scheduled-tasks/{id}`
pub async fn delete(
    auth: AuthUser,
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> AppResult<StatusCode> {
    let mut reader = state.db.clone();
    let existing = ScheduleTask::filter_by_id(id)
        .first()
        .exec(&mut reader)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("定时任务 id={id} 不存在")))?;

    if state.running_tasks.is_running(existing.id) {
        return Err(AppError::Conflict(format!(
            "定时任务「{}」(id={id}) 正在执行中，请等待完成后再删除",
            existing.name
        )));
    }

    retry_on_conflict(|| {
        let mut db = state.db.clone();
        async move { ScheduleTask::delete_by_id(&mut db, id).await }
    })
    .await?;

    state.task_backoffs.clear(existing.id);
    state.scheduler_notify.notify_one();

    tracing::info!(
        task_id = id,
        task_name = %existing.name,
        deleted_by = %auth.username,
        "scheduled task deleted"
    );

    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/scheduled-tasks/{id}/run`
pub async fn trigger_run(
    auth: AuthUser,
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> AppResult<(StatusCode, Json<TriggerScheduledTaskResponse>)> {
    let mut db = state.db.clone();
    let task = ScheduleTask::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("定时任务 id={id} 不存在")))?;

    let runner = runner_repo::find_runner_by_id(&state.db, task.runner_id)
        .await?
        .ok_or_else(|| {
            AppError::BadRequest(format!(
                "定时任务「{}」关联的运行函数 id={} 不存在",
                task.name, task.runner_id
            ))
        })?;

    let runner_id = runner.id;
    let runner_key = runner.runner_key.clone();
    let task_name = task.name.clone();
    trigger_manual_run(state, task, &runner)?;

    tracing::info!(
        task_id = id,
        task_name = %task_name,
        runner_id,
        runner_key = %runner_key,
        triggered_by = %auth.username,
        "manual scheduled task run triggered"
    );

    Ok((
        StatusCode::ACCEPTED,
        Json(TriggerScheduledTaskResponse {
            task_id: id,
            task_name: task_name.clone(),
            runner_id,
            runner_key,
            status: "accepted",
            message: format!("已触发定时任务「{task_name}」的异步执行"),
        }),
    ))
}

async fn resolve_usable_runner(
    db: &toasty::Db,
    registry: &RunnerRegistry,
    runner_id: Option<i64>,
    runner_key: Option<&str>,
) -> AppResult<ScheduleRunner> {
    let runner = if let Some(id) = runner_id {
        runner_repo::find_runner_by_id(db, id)
            .await?
            .ok_or_else(|| AppError::BadRequest(format!("运行函数 id={id} 不存在")))?
    } else {
        let key = runner_key
            .map(normalize_key_identifier)
            .ok_or_else(|| AppError::BadRequest("必须指定 runner_id 或 runner_key".to_string()))?;

        runner_repo::find_runner_by_key(db, &key)
            .await?
            .ok_or_else(|| {
                let available = registry.list_keys();
                let hint = if available.is_empty() {
                    "当前无可用运行函数".to_string()
                } else {
                    format!("当前已注册运行函数: {}", available.join(", "))
                };
                AppError::BadRequest(format!("未知的运行函数 '{key}'（{hint}）"))
            })?
    };

    if !runner.enabled {
        return Err(AppError::BadRequest(format!(
            "运行函数 '{}' 已被禁用，请先启用后再绑定",
            runner.runner_key
        )));
    }

    if !registry.contains(&runner.runner_key) {
        return Err(AppError::BadRequest(format!(
            "运行函数 '{}' 当前未在运行时注册，无法绑定",
            runner.runner_key
        )));
    }

    Ok(runner)
}

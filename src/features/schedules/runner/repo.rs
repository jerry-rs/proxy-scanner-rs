use crate::db::retry_on_conflict;
use crate::models::ScheduleRunner;

/// 更新运行函数元数据的参数集合。
#[derive(Debug, Clone)]
pub struct UpdateScheduleRunnerConfig {
    pub name: Option<String>,
    pub description: Option<String>,
    pub enabled: Option<bool>,
}

/// 启动期幂等同步运行函数到 `schedule_runners` 表：
/// - 若不存在则创建（默认启用）；
/// - 若为旧表迁移产生的占位记录（`name == runner_key && description.is_empty()`），自动回填默认展示名与说明；
/// - 其余情况保留管理员自定义修改。
pub async fn sync_runner(
    db: &toasty::Db,
    runner_key: &str,
    default_name: &str,
    default_description: &str,
) -> toasty::Result<ScheduleRunner> {
    let key = runner_key.trim().to_ascii_lowercase();
    let name = default_name.trim().to_string();
    let description = default_description.trim().to_string();

    if let Some(existing) = find_runner_by_key(db, &key).await? {
        if existing.name == existing.runner_key && existing.description.is_empty() {
            let id = existing.id;
            retry_on_conflict(|| {
                let mut db = db.clone();
                let name = name.clone();
                let description = description.clone();
                async move {
                    ScheduleRunner::update_by_id(id)
                        .name(name)
                        .description(description)
                        .exec(&mut db)
                        .await
                }
            })
            .await?;

            if let Some(reloaded) = find_runner_by_id(db, id).await? {
                return Ok(reloaded);
            }
        }
        return Ok(existing);
    }

    retry_on_conflict(|| {
        let mut db = db.clone();
        let key = key.clone();
        let name = name.clone();
        let description = description.clone();
        async move {
            ScheduleRunner::create()
                .runner_key(key)
                .name(name)
                .description(description)
                .exec(&mut db)
                .await
        }
    })
    .await
}

pub async fn list_runners(db: &toasty::Db) -> toasty::Result<Vec<ScheduleRunner>> {
    let mut reader = db.clone();
    ScheduleRunner::all()
        .order_by(ScheduleRunner::fields().id().asc())
        .exec(&mut reader)
        .await
}

pub async fn find_runner_by_id(
    db: &toasty::Db,
    id: i64,
) -> toasty::Result<Option<ScheduleRunner>> {
    let mut reader = db.clone();
    ScheduleRunner::filter_by_id(id)
        .first()
        .exec(&mut reader)
        .await
}

pub async fn find_runner_by_key(
    db: &toasty::Db,
    runner_key: &str,
) -> toasty::Result<Option<ScheduleRunner>> {
    let mut reader = db.clone();
    ScheduleRunner::filter_by_runner_key(runner_key)
        .first()
        .exec(&mut reader)
        .await
}

pub async fn update_runner(
    db: &toasty::Db,
    id: i64,
    patch: UpdateScheduleRunnerConfig,
) -> toasty::Result<Option<ScheduleRunner>> {
    retry_on_conflict(|| {
        let mut db = db.clone();
        let patch = patch.clone();
        async move {
            let Some(current) = ScheduleRunner::filter_by_id(id).first().exec(&mut db).await?
            else {
                return Ok(None);
            };

            let next_name = patch.name.unwrap_or(current.name);
            let next_description = patch.description.unwrap_or(current.description);
            let next_enabled = patch.enabled.unwrap_or(current.enabled);

            ScheduleRunner::update_by_id(id)
                .name(next_name)
                .description(next_description)
                .enabled(next_enabled)
                .exec(&mut db)
                .await?;

            ScheduleRunner::filter_by_id(id).first().exec(&mut db).await
        }
    })
    .await
}

pub async fn delete_runner(db: &toasty::Db, id: i64) -> toasty::Result<()> {
    retry_on_conflict(|| {
        let mut db = db.clone();
        async move { ScheduleRunner::delete_by_id(&mut db, id).await }
    })
    .await
}

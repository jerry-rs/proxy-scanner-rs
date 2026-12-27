pub mod runner;
pub mod task;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use dashmap::DashMap;
use jiff::Timestamp;
use tokio::task::JoinHandle;

use crate::error::{AppError, AppResult};
use crate::models::{ScheduleRunner, ScheduleTask};
use crate::state::{AppState, InFlightGuard};

use runner::RunnerFn;
use runner::repo as runner_repo;
use task::repo as task_repo;

pub use runner::{BUILTIN_RUNNERS, RunnerRegistry, register_builtin_runners};

/// 调度器空闲/远程未来计划的最大单次睡眠上限（防止系统时钟跳变导致长时间漏检）。
const MAX_IDLE_SLEEP: Duration = Duration::from_secs(60);
/// 查询调度表异常时的退避间隔。
const ERROR_POLL_BACKOFF: Duration = Duration::from_secs(5);
/// 任务完成状态写库失败后的单任务退避间隔，防止 `next_run_at` 未推进导致热循环重试。
const PERSIST_FAILURE_BACKOFF: Duration = Duration::from_secs(15);

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(runner::router())
        .merge(task::router())
}

// ---------------------------------------------------------------------------
// 定时任务异常退避与调度引擎
// ---------------------------------------------------------------------------

/// 定时任务异常退避冷却表（当任务完成写库失败时避免调度器零延迟死循环重试）。
#[derive(Debug, Clone, Default)]
pub struct TaskBackoffs(Arc<DashMap<i64, Instant>>);

impl TaskBackoffs {
    pub fn set_backoff(&self, task_id: i64, duration: Duration) {
        self.0.insert(task_id, Instant::now() + duration);
    }

    pub fn clear(&self, task_id: i64) {
        self.0.remove(&task_id);
    }

    /// 返回该任务剩余退避时长；若已过期或不存在则清理并返回 `None`。
    pub fn remaining(&self, task_id: i64, now: Instant) -> Option<Duration> {
        let deadline = self.0.get(&task_id).map(|entry| *entry)?;
        if deadline > now {
            Some(deadline.saturating_duration_since(now))
        } else {
            self.0.remove_if(&task_id, |_, v| *v <= now);
            None
        }
    }
}

/// 启动数据库驱动的定时任务调度器后台任务。
pub fn spawn_scheduler_task(state: AppState) -> JoinHandle<()> {
    tokio::spawn(run_scheduler(state))
}

/// 统一数据库驱动的定时任务调度器：
/// - 按启用任务中最近的 `next_run_at` 与异常退避截止时间动态睡眠，避免无意义每秒轮询；
/// - 运行函数通过 `AppState::runner_registry` 动态查找，支持运行时热增删；
/// - 优雅停机时通过 `TaskTracker` 等待所有自动派发与手动触发的在途任务完成状态回写。
async fn run_scheduler(state: AppState) {
    tracing::info!("database-driven scheduled task dispatcher started");

    loop {
        if state.shutdown.is_cancelled() {
            break;
        }

        // 先注册通知再读数据库，避免检查期间的配置变更/任务结束通知在进入 select 前遗漏。
        let notified = state.scheduler_notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        let next_wait = match dispatch_due_tasks(&state).await {
            Ok(wait) => wait.map(|d| d.min(MAX_IDLE_SLEEP)),
            Err(err) => {
                tracing::error!(error = ?err, "failed to dispatch due scheduled tasks");
                Some(ERROR_POLL_BACKOFF)
            }
        };

        tokio::select! {
            biased;
            () = state.shutdown.cancelled() => {
                tracing::info!("scheduled task dispatcher received shutdown signal");
                break;
            }
            () = &mut notified => {}
            () = async {
                match next_wait {
                    Some(wait) => tokio::time::sleep(wait).await,
                    None => std::future::pending::<()>().await,
                }
            } => {}
        }
    }

    // 优雅停机：关闭 TaskTracker 并等待所有自动/手动派发的在途任务回写完中断状态
    state.task_tracker.close();
    state.task_tracker.wait().await;

    tracing::info!("database-driven scheduled task dispatcher stopped");
}

async fn dispatch_due_tasks(state: &AppState) -> toasty::Result<Option<Duration>> {
    let mut reader = state.db.clone();
    let tasks = ScheduleTask::all()
        .filter(ScheduleTask::fields().enabled().eq(true))
        .order_by(ScheduleTask::fields().id().asc())
        .exec(&mut reader)
        .await?;

    let runners_by_id: HashMap<i64, ScheduleRunner> = runner_repo::list_runners(&state.db)
        .await?
        .into_iter()
        .map(|r| (r.id, r))
        .collect();

    let now = Timestamp::now();
    let now_mono = Instant::now();
    let mut min_wait: Option<Duration> = None;

    for task in tasks {
        if state.shutdown.is_cancelled() {
            break;
        }

        let Some(runner) = runners_by_id.get(&task.runner_id) else {
            tracing::warn!(
                task_id = task.id,
                task_name = %task.name,
                runner_id = task.runner_id,
                "scheduled task references missing schedule_runner, skipping"
            );
            continue;
        };

        if !runner.enabled {
            tracing::debug!(
                task_id = task.id,
                task_name = %task.name,
                runner_key = %runner.runner_key,
                "scheduled task runner is disabled, skipping"
            );
            continue;
        }

        let Some(runner_fn) = state.runner_registry.get(&runner.runner_key) else {
            tracing::warn!(
                task_id = task.id,
                task_name = %task.name,
                runner_key = %runner.runner_key,
                "unregistered scheduled task runner, skipping"
            );
            continue;
        };

        if let Some(backoff_wait) = state.task_backoffs.remaining(task.id, now_mono) {
            tracing::debug!(
                task_id = task.id,
                task_name = %task.name,
                backoff_ms = backoff_wait.as_millis(),
                "scheduled task is in persistence failure backoff, skipping"
            );
            update_min_wait(&mut min_wait, backoff_wait);
            continue;
        }

        if let Some(next_run) = task.next_run_at
            && now < next_run
        {
            update_min_wait(&mut min_wait, next_run.duration_since(now).unsigned_abs());
            continue;
        }

        let Some(guard) = state.running_tasks.try_acquire(task.id) else {
            tracing::debug!(
                task_id = task.id,
                task_name = %task.name,
                "scheduled task is already running, skipping"
            );
            continue;
        };

        spawn_tracked_task(
            state.clone(),
            task.id,
            task.name,
            runner.runner_key.clone(),
            runner_fn,
            false,
            guard,
        );
    }

    Ok(min_wait)
}

/// 手动立即触发指定定时任务执行：
/// - 停机期间返回 `503 Service Unavailable`；
/// - 绑定运行函数被禁用或未注册返回 `400 Bad Request`；
/// - 若任务已在运行返回 `409 Conflict`；
/// - 通过 `TaskTracker` 统一纳管，确保停机时优雅等待状态落盘。
pub fn trigger_manual_run(
    state: AppState,
    task: ScheduleTask,
    runner: &ScheduleRunner,
) -> AppResult<()> {
    if state.shutdown.is_cancelled() || state.task_tracker.is_closed() {
        return Err(AppError::ServiceUnavailable(
            "服务正在关闭，暂无法触发新的定时任务".to_string(),
        ));
    }

    if !runner.enabled {
        return Err(AppError::BadRequest(format!(
            "定时任务「{}」绑定的运行函数 '{}' 已被禁用，请先启用后再执行",
            task.name, runner.runner_key
        )));
    }

    let Some(runner_fn) = state.runner_registry.get(&runner.runner_key) else {
        return Err(AppError::BadRequest(format!(
            "定时任务「{}」绑定的运行函数 '{}' 未注册或已被移除",
            task.name, runner.runner_key
        )));
    };

    let Some(guard) = state.running_tasks.try_acquire(task.id) else {
        return Err(AppError::Conflict(format!(
            "定时任务「{}」(id={}) 正在执行中，请稍后再试",
            task.name, task.id
        )));
    };

    state.task_backoffs.clear(task.id);
    spawn_tracked_task(
        state,
        task.id,
        task.name,
        runner.runner_key.clone(),
        runner_fn,
        true,
        guard,
    );
    Ok(())
}

fn spawn_tracked_task(
    state: AppState,
    task_id: i64,
    task_name: String,
    runner_key: String,
    runner_fn: RunnerFn,
    manual: bool,
    guard: InFlightGuard,
) {
    let tracker = state.task_tracker.clone();
    tracker.spawn(async move {
        let body = runner_fn(state.clone(), manual);
        execute_with_panic_isolation(state, task_id, task_name, runner_key, manual, guard, body)
            .await;
    });
}

async fn execute_with_panic_isolation<Fut>(
    state: AppState,
    task_id: i64,
    task_name: String,
    runner_key: String,
    manual: bool,
    guard: InFlightGuard,
    body: Fut,
) where
    Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
{
    let started_at = Timestamp::now();
    let started = Instant::now();

    if let Err(err) = task_repo::mark_task_started(&state.db, task_id, started_at).await {
        tracing::warn!(
            task_id,
            task_name = %task_name,
            runner_key = %runner_key,
            error = %err,
            "failed to mark scheduled task as running"
        );
    }

    tracing::debug!(
        task_id,
        task_name = %task_name,
        runner_key = %runner_key,
        manual,
        "executing scheduled task"
    );

    // 在子任务中执行业务体，确保发生 panic 时被外层捕获并回写失败状态，避免 DB 滞留 running。
    let join_res = tokio::spawn(body).await;

    let outcome = match join_res {
        Ok(res) => res,
        Err(join_err) => {
            tracing::error!(
                task_id,
                task_name = %task_name,
                runner_key = %runner_key,
                error = ?join_err,
                elapsed_ms = started.elapsed().as_millis(),
                "scheduled task panicked"
            );
            Err(format!("任务执行发生异常中断 (panic): {join_err}"))
        }
    };

    finalize_task_execution(state, task_id, task_name, manual, started, outcome, guard).await;
}

async fn finalize_task_execution(
    state: AppState,
    task_id: i64,
    task_name: String,
    manual: bool,
    started: Instant,
    outcome: Result<(), String>,
    guard: InFlightGuard,
) {
    let finished_at = Timestamp::now();

    if state.shutdown.is_cancelled() {
        if let Err(err) = task_repo::mark_task_interrupted(&state.db, task_id).await {
            tracing::warn!(
                task_id,
                task_name = %task_name,
                error = %err,
                "failed to reset interrupted scheduled task status"
            );
        }
        tracing::info!(
            task_id,
            task_name = %task_name,
            elapsed_ms = started.elapsed().as_millis(),
            "scheduled task interrupted by shutdown"
        );
        drop(guard);
        return;
    }

    let error_msg = match outcome {
        Ok(()) => None,
        Err(err) => {
            tracing::error!(
                task_id,
                task_name = %task_name,
                error = %err,
                elapsed_ms = started.elapsed().as_millis(),
                "scheduled task execution failed"
            );
            Some(err)
        }
    };

    let succeeded = error_msg.is_none();
    if let Err(err) =
        task_repo::mark_task_finished(&state.db, task_id, finished_at, error_msg).await
    {
        tracing::error!(
            task_id,
            task_name = %task_name,
            backoff_secs = PERSIST_FAILURE_BACKOFF.as_secs(),
            error = %err,
            "failed to persist scheduled task completion state; applying retry backoff"
        );
        state
            .task_backoffs
            .set_backoff(task_id, PERSIST_FAILURE_BACKOFF);
    } else {
        state.task_backoffs.clear(task_id);
        if succeeded {
            tracing::debug!(
                task_id,
                task_name = %task_name,
                manual,
                elapsed_ms = started.elapsed().as_millis(),
                "scheduled task finished"
            );
        }
    }

    drop(guard);
    state.scheduler_notify.notify_one();
}

fn update_min_wait(min_wait: &mut Option<Duration>, candidate: Duration) {
    let clamped = candidate.max(Duration::from_millis(1));
    *min_wait = Some(match *min_wait {
        Some(existing) => existing.min(clamped),
        None => clamped,
    });
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use jiff::SignedDuration;
    use tokio::sync::oneshot;
    use tokio_util::sync::CancellationToken;

    use super::*;
    use crate::config::{AuthConfig, BootstrapConfig, Config, GovernorConfig, ScheduleConfig};
    use crate::db;
    use crate::features::auth;
    use crate::models::schedule_task::{ScheduleType, TaskStatus};
    use runner::repo::UpdateScheduleRunnerConfig;
    use task::repo::CreateScheduleTaskConfig;

    async fn disable_all_tasks(db: &toasty::Db) -> toasty::Result<()> {
        let mut writer = db.clone();
        for task in ScheduleTask::all().exec(&mut writer).await? {
            ScheduleTask::update_by_id(task.id)
                .enabled(false)
                .next_run_at(None)
                .exec(&mut writer)
                .await?;
        }
        Ok(())
    }

    async fn build_test_state() -> anyhow::Result<(AppState, ScheduleTask, ScheduleRunner)> {
        let config = Config {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            database_url: "turso::memory:".to_string(),
            auth: AuthConfig::new("unit-test-scheduler-secret-key-0123456789", 3600, false)?,
            governor: GovernorConfig::from_per_second(20, 100, Duration::from_secs(60)),
            schedule: ScheduleConfig::new(
                16,
                Duration::from_millis(200),
                Duration::from_millis(500),
                4,
            ),
        };
        let bootstrap = BootstrapConfig {
            admin_username: "admin".to_string(),
            admin_password: "admin-password-123".to_string(),
            scan_poll_interval: Duration::from_secs(60),
            speed_test_interval: Duration::from_secs(60),
        };

        let db = db::init_db(&config.database_url).await?;
        db::bootstrap(&db, bootstrap, auth::hash_password).await?;

        let mut reader = db.clone();
        let cidr_runner = runner_repo::find_runner_by_key(&db, "proxy_cidr_scan")
            .await?
            .ok_or_else(|| anyhow::anyhow!("missing proxy_cidr_scan runner"))?;
        let cidr_task = ScheduleTask::all()
            .filter(ScheduleTask::fields().runner_id().eq(cidr_runner.id))
            .first()
            .exec(&mut reader)
            .await?
            .ok_or_else(|| anyhow::anyhow!("missing proxy_cidr_scan task"))?;

        let state = AppState::new(db, Arc::new(config), CancellationToken::new());
        register_builtin_runners(&state.runner_registry);
        Ok((state, cidr_task, cidr_runner))
    }

    #[tokio::test]
    async fn trigger_manual_run_rejects_during_shutdown() -> anyhow::Result<()> {
        let (state, task, runner) = build_test_state().await?;
        let task_id = task.id;
        state.shutdown.cancel();

        let err = trigger_manual_run(state.clone(), task, &runner)
            .expect_err("manual run should be rejected after shutdown");
        assert!(matches!(err, AppError::ServiceUnavailable(_)));
        assert!(!state.running_tasks.is_running(task_id));
        assert!(state.task_tracker.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn backoff_suppresses_dispatch_and_computes_dynamic_wait() -> anyhow::Result<()> {
        let (state, task, _) = build_test_state().await?;

        let mut writer = state.db.clone();
        let now = Timestamp::now();
        ScheduleTask::update_by_id(task.id)
            .next_run_at(now)
            .exec(&mut writer)
            .await?;

        let speed_runner = runner_repo::find_runner_by_key(&state.db, "proxy_node_test")
            .await?
            .ok_or_else(|| anyhow::anyhow!("missing proxy_node_test runner"))?;
        let speed_task = ScheduleTask::all()
            .filter(ScheduleTask::fields().runner_id().eq(speed_runner.id))
            .first()
            .exec(&mut writer)
            .await?
            .ok_or_else(|| anyhow::anyhow!("missing speed test task"))?;
        ScheduleTask::update_by_id(speed_task.id)
            .enabled(false)
            .next_run_at(None)
            .exec(&mut writer)
            .await?;

        state
            .task_backoffs
            .set_backoff(task.id, Duration::from_secs(10));

        let next_wait = dispatch_due_tasks(&state).await?;
        assert!(!state.running_tasks.is_running(task.id));
        let wait = next_wait.ok_or_else(|| anyhow::anyhow!("expected backoff wait duration"))?;
        assert!(wait > Duration::ZERO && wait <= Duration::from_secs(10));

        state.task_backoffs.clear(task.id);
        let future_run = Timestamp::now()
            .checked_add(SignedDuration::from_secs(30))
            .expect("valid future timestamp");
        ScheduleTask::update_by_id(task.id)
            .next_run_at(future_run)
            .exec(&mut writer)
            .await?;

        let future_wait = dispatch_due_tasks(&state)
            .await?
            .ok_or_else(|| anyhow::anyhow!("expected dynamic future wait"))?;
        assert!(future_wait >= Duration::from_secs(28) && future_wait <= Duration::from_secs(31));
        Ok(())
    }

    #[tokio::test]
    async fn panic_in_task_body_persists_failed_status_and_releases_lock() -> anyhow::Result<()> {
        let (state, task, runner) = build_test_state().await?;
        let guard = state
            .running_tasks
            .try_acquire(task.id)
            .ok_or_else(|| anyhow::anyhow!("failed to acquire guard"))?;

        execute_with_panic_isolation(
            state.clone(),
            task.id,
            task.name.clone(),
            runner.runner_key.clone(),
            true,
            guard,
            async {
                panic!("simulated scheduler task crash");
            },
        )
        .await;

        assert!(!state.running_tasks.is_running(task.id));

        let mut reader = state.db.clone();
        let persisted = ScheduleTask::get_by_id(&mut reader, task.id).await?;
        assert_eq!(persisted.status, TaskStatus::Failed);
        assert_eq!(persisted.run_count, 1);
        assert!(
            persisted
                .last_error
                .as_deref()
                .is_some_and(|msg| msg.contains("panic"))
        );
        assert!(persisted.next_run_at.is_some());
        Ok(())
    }

    #[tokio::test]
    async fn scheduler_graceful_shutdown_waits_for_tracked_manual_tasks() -> anyhow::Result<()> {
        let (state, _, _) = build_test_state().await?;
        disable_all_tasks(&state.db).await?;

        let (release_tx, release_rx) = oneshot::channel::<()>();
        let manual_finished = Arc::new(AtomicBool::new(false));
        let finished_flag = Arc::clone(&manual_finished);

        state.task_tracker.spawn(async move {
            let _ = release_rx.await;
            finished_flag.store(true, Ordering::SeqCst);
        });

        let scheduler_handle = tokio::spawn(run_scheduler(state.clone()));
        tokio::task::yield_now().await;

        state.shutdown.cancel();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!scheduler_handle.is_finished());
        assert!(!manual_finished.load(Ordering::SeqCst));

        let _ = release_tx.send(());
        tokio::time::timeout(Duration::from_secs(2), scheduler_handle).await??;
        assert!(manual_finished.load(Ordering::SeqCst));
        Ok(())
    }

    #[tokio::test]
    async fn dynamic_registry_supports_register_multiple_instances_and_unregister()
    -> anyhow::Result<()> {
        let (state, _, _) = build_test_state().await?;

        // 停用默认任务，专测动态注册与多任务共享同一运行函数
        disable_all_tasks(&state.db).await?;

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);
        state
            .runner_registry
            .register("dynamic_counter", move |_state, _manual| {
                let hits = Arc::clone(&hits_clone);
                async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                }
            });
        assert!(state.runner_registry.contains("dynamic_counter"));

        let dynamic_runner = runner_repo::sync_runner(
            &state.db,
            "dynamic_counter",
            "动态计数器任务",
            "运行时动态注册的测试运行函数",
        )
        .await?;

        // 绑定同一运行函数到两条不同名称的任务实例
        let job_a = task_repo::create_task(
            &state.db,
            CreateScheduleTaskConfig {
                runner_id: dynamic_runner.id,
                name: "白天计数".to_string(),
                description: String::new(),
                enabled: true,
                schedule_type: ScheduleType::FixedDelay,
                interval_secs: 300,
                cron_expr: None,
            },
        )
        .await?;
        let job_b = task_repo::create_task(
            &state.db,
            CreateScheduleTaskConfig {
                runner_id: dynamic_runner.id,
                name: "夜间计数".to_string(),
                description: String::new(),
                enabled: true,
                schedule_type: ScheduleType::Cron,
                interval_secs: 60,
                cron_expr: Some("0 3 * * *".to_string()),
            },
        )
        .await?;
        let job_a_id = job_a.id;
        let job_b_id = job_b.id;

        // 两条实例均可立即执行并共用同一动态运行函数
        trigger_manual_run(state.clone(), job_a, &dynamic_runner)?;
        trigger_manual_run(state.clone(), job_b, &dynamic_runner)?;
        state.task_tracker.close();
        state.task_tracker.wait().await;
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        // 禁用运行函数后拒绝手动执行
        let disabled_runner = runner_repo::update_runner(
            &state.db,
            dynamic_runner.id,
            UpdateScheduleRunnerConfig {
                name: None,
                description: None,
                enabled: Some(false),
            },
        )
        .await?
        .ok_or_else(|| anyhow::anyhow!("missing dynamic runner"))?;

        let mut reader = state.db.clone();
        let reloaded_a = ScheduleTask::filter_by_id(job_a_id)
            .first()
            .exec(&mut reader)
            .await?
            .ok_or_else(|| anyhow::anyhow!("missing job_a"))?;
        assert_eq!(reloaded_a.run_count, 1);

        let fresh_state = AppState {
            task_tracker: tokio_util::task::TaskTracker::new(),
            ..state.clone()
        };
        let err = trigger_manual_run(fresh_state.clone(), reloaded_a, &disabled_runner)
            .expect_err("disabled runner should be rejected");
        assert!(matches!(err, AppError::BadRequest(_)));

        // 动态注销运行函数后，不能再触发该运行函数任务
        assert!(state.runner_registry.unregister("dynamic_counter"));
        assert!(!state.runner_registry.contains("dynamic_counter"));

        let reloaded_b = ScheduleTask::filter_by_id(job_b_id)
            .first()
            .exec(&mut reader)
            .await?
            .ok_or_else(|| anyhow::anyhow!("missing job_b"))?;
        let err = trigger_manual_run(fresh_state, reloaded_b, &dynamic_runner)
            .expect_err("unregistered runner should be rejected");
        assert!(matches!(err, AppError::BadRequest(_)));
        Ok(())
    }
}

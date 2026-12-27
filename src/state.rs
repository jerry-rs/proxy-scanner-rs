use std::marker::PhantomData;
use std::sync::Arc;

use axum::extract::FromRef;
use dashmap::DashSet;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::Config;
use crate::features::schedules::{RunnerRegistry, TaskBackoffs};

/// 按 `i64` ID 无锁防重入集合（Drop 守卫自动释放；通过 `Tag` 区分不同业务 `FromRef` 类型）。
#[derive(Debug)]
pub struct InFlightSet<Tag>(Arc<DashSet<i64>>, PhantomData<fn() -> Tag>);

impl<Tag> Clone for InFlightSet<Tag> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0), PhantomData)
    }
}

impl<Tag> Default for InFlightSet<Tag> {
    fn default() -> Self {
        Self(Arc::new(DashSet::new()), PhantomData)
    }
}

impl<Tag> InFlightSet<Tag> {
    /// 尝试获取指定 ID 的防重入锁；成功返回 RAII 守卫，已存在返回 `None`。
    pub fn try_acquire(&self, id: i64) -> Option<InFlightGuard> {
        self.0
            .insert(id)
            .then(|| InFlightGuard(Arc::clone(&self.0), id))
    }

    pub fn contains(&self, id: i64) -> bool {
        self.0.contains(&id)
    }
}

/// RAII 防重入守卫：无论任务正常完成、取消还是 panic，Drop 时自动释放锁。
pub struct InFlightGuard(Arc<DashSet<i64>>, i64);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.remove(&self.1);
    }
}

#[derive(Debug)]
pub struct RunningScanCidrTag;
/// 正在扫描中的网段 ID 防重入集合。
pub type RunningScanCidr = InFlightSet<RunningScanCidrTag>;

impl RunningScanCidr {
    pub fn is_scanning(&self, cidr_id: i64) -> bool {
        self.contains(cidr_id)
    }
}

#[derive(Debug)]
pub struct ScheduledTaskTag;
/// 正在执行中的定时任务 ID 防重入集合。
pub type RunningScheduledTasks = InFlightSet<ScheduledTaskTag>;

impl RunningScheduledTasks {
    pub fn is_running(&self, task_id: i64) -> bool {
        self.contains(task_id)
    }
}

/// 全局应用状态，通过 `FromRef` 允许各 Handler 与 Extractor 按需注入子状态。
#[derive(Debug, Clone, FromRef)]
pub struct AppState {
    pub db: toasty::Db,
    pub config: Arc<Config>,
    pub running_cidr: RunningScanCidr,
    pub running_tasks: RunningScheduledTasks,
    pub task_backoffs: TaskBackoffs,
    pub task_tracker: TaskTracker,
    pub runner_registry: RunnerRegistry,
    pub scheduler_notify: Arc<Notify>,
    pub shutdown: CancellationToken,
}

impl AppState {
    pub fn new(db: toasty::Db, config: Arc<Config>, shutdown: CancellationToken) -> Self {
        Self {
            db,
            config,
            running_cidr: RunningScanCidr::default(),
            running_tasks: RunningScheduledTasks::default(),
            task_backoffs: TaskBackoffs::default(),
            task_tracker: TaskTracker::new(),
            runner_registry: RunnerRegistry::new(),
            scheduler_notify: Arc::new(Notify::new()),
            shutdown,
        }
    }
}

use jiff::Timestamp;

use crate::models::ScheduleTask;

/// 定时任务运行函数表（`schedule_runners`）。
/// 持久化管理可供 `schedule_tasks` 绑定的运行函数元数据与启停开关；
/// 具体的 Rust 异步执行体由运行时 `RunnerRegistry` 按 `runner_key` 提供。
#[derive(Debug, toasty::Model)]
#[table = "schedule_runners"]
pub struct ScheduleRunner {
    #[key]
    #[auto]
    pub id: i64,

    /// 运行函数唯一标识（对应运行时 `RunnerRegistry` 的注册 key，例如 `proxy_cidr_scan`）。
    #[unique]
    pub runner_key: String,

    /// 运行函数展示名称。
    pub name: String,

    /// 运行函数职责说明。
    pub description: String,

    /// 是否启用；禁用后禁止新任务绑定，已有任务也不会自动调度或手动触发。
    #[default(true)]
    pub enabled: bool,

    #[has_many]
    pub schedule_tasks: toasty::Deferred<Vec<ScheduleTask>>,

    #[auto]
    pub created_at: Timestamp,

    #[auto]
    pub updated_at: Timestamp,
}

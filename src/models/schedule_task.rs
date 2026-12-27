use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::ScheduleRunner;

/// 定时任务调度模式（Toasty 嵌入式单列枚举，按 `snake_case` 持久化为 `"fixed_delay"` / `"cron"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, toasty::Embed)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleType {
    /// 固定延迟：上一个任务完成后，再间隔 `interval_secs` 秒执行下一次。
    #[serde(alias = "interval")]
    FixedDelay,
    /// 按 Cron 表达式定时执行（本地时区）。
    Cron,
}

/// 定时任务执行状态（Toasty 嵌入式单列枚举，按 `snake_case` 持久化为 `"idle"` / `"running"` / `"succeeded"` / `"failed"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, toasty::Embed)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Idle,
    Running,
    Succeeded,
    Failed,
}

/// 定时任务调度表（`schedule_tasks`）。
#[derive(Debug, toasty::Model)]
#[table = "schedule_tasks"]
pub struct ScheduleTask {
    #[key]
    #[auto]
    pub id: i64,

    /// 关联的运行函数 ID（外键关联 `schedule_runners.id`，同一运行函数可绑定多条任务）。
    #[index]
    pub runner_id: i64,

    #[belongs_to(key = runner_id, references = id)]
    pub schedule_runner: toasty::Deferred<ScheduleRunner>,

    /// 任务唯一展示名称。
    #[unique]
    pub name: String,

    /// 任务职责说明。
    pub description: String,

    /// 是否启用定时调度。
    #[default(true)]
    pub enabled: bool,

    /// 调度模式：`fixed_delay`（完成后间隔执行）或 `cron`（Cron 表达式执行）。
    #[default(ScheduleType::FixedDelay)]
    pub schedule_type: ScheduleType,

    /// 完成间隔模式下的间隔秒数（上一轮任务结束后等待该时长再执行下一轮）。
    pub interval_secs: i64,

    /// Cron 模式下的表达式（支持 5 段/6 段及常用别名，`schedule_type == Cron` 时必填）。
    pub cron_expr: Option<String>,

    /// 任务当前/最近一次状态：`idle` / `running` / `succeeded` / `failed`。
    #[default(TaskStatus::Idle)]
    pub status: TaskStatus,

    /// 最近一次开始执行时间。
    pub last_started_at: Option<Timestamp>,

    /// 最近一次执行完成时间。
    pub last_finished_at: Option<Timestamp>,

    /// 下次计划执行时间；禁用时为 `None`。
    pub next_run_at: Option<Timestamp>,

    /// 累计执行完成次数。
    #[default(0)]
    pub run_count: i64,

    /// 最近一次失败原因；成功执行后清空为 `None`。
    pub last_error: Option<String>,

    #[auto]
    pub created_at: Timestamp,

    #[auto]
    pub updated_at: Timestamp,
}

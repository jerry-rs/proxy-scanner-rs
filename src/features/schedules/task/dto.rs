use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::extractor::deserialize_double_option;
use crate::models::schedule_task::{ScheduleType, TaskStatus};
use crate::models::{ScheduleRunner, ScheduleTask};
use crate::validate::{
    validate_cron_expr, validate_not_blank, validate_runner_key, validate_trimmed_max_64,
    validate_trimmed_max_255,
};

pub const DEFAULT_INTERVAL_SECS: i64 = 60;

#[derive(Debug, Serialize)]
pub struct ScheduledTaskResponse {
    pub id: i64,
    pub runner_id: i64,
    pub runner_key: String,
    pub runner_name: String,
    pub runner_enabled: bool,
    pub runner_available: bool,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub schedule_type: ScheduleType,
    pub interval_secs: i64,
    pub cron_expr: Option<String>,
    pub status: TaskStatus,
    pub is_running: bool,
    pub last_started_at: Option<Timestamp>,
    pub last_finished_at: Option<Timestamp>,
    pub next_run_at: Option<Timestamp>,
    pub run_count: i64,
    pub last_error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ScheduledTaskResponse {
    pub fn from_model(
        model: ScheduleTask,
        runner: Option<&ScheduleRunner>,
        is_running: bool,
        runner_available: bool,
    ) -> Self {
        Self {
            id: model.id,
            runner_id: model.runner_id,
            runner_key: runner.map(|r| r.runner_key.clone()).unwrap_or_default(),
            runner_name: runner.map(|r| r.name.clone()).unwrap_or_default(),
            runner_enabled: runner.is_some_and(|r| r.enabled),
            runner_available,
            name: model.name,
            description: model.description,
            enabled: model.enabled,
            schedule_type: model.schedule_type,
            interval_secs: model.interval_secs,
            cron_expr: model.cron_expr,
            status: model.status,
            is_running,
            last_started_at: model.last_started_at,
            last_finished_at: model.last_finished_at,
            next_run_at: model.next_run_at,
            run_count: model.run_count,
            last_error: model.last_error,
            created_at: model.created_at,
            updated_at: model.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, Validate)]
pub struct CreateScheduledTaskRequest {
    /// 运行函数 ID（优先于 `runner_key`）。
    #[validate(range(min = 1, message = "运行函数 ID runner_id 必须大于 0"))]
    pub runner_id: Option<i64>,
    /// 运行函数标识（当未传 `runner_id` 时使用）。
    #[validate(custom(function = "validate_runner_key"))]
    pub runner_key: Option<String>,
    #[validate(
        custom(function = "validate_not_blank", message = "定时任务名称 name 不能为空"),
        custom(
            function = "validate_trimmed_max_64",
            message = "定时任务名称 name 长度不能超过 64 个字符"
        )
    )]
    pub name: String,
    #[validate(custom(
        function = "validate_trimmed_max_255",
        message = "定时任务说明 description 长度不能超过 255 个字符"
    ))]
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub schedule_type: Option<ScheduleType>,
    #[validate(range(min = 1, message = "调度间隔 interval_secs 必须大于 0"))]
    pub interval_secs: Option<i64>,
    #[validate(custom(function = "validate_cron_expr"))]
    pub cron_expr: Option<String>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct UpdateScheduledTaskRequest {
    #[validate(range(min = 1, message = "运行函数 ID runner_id 必须大于 0"))]
    pub runner_id: Option<i64>,
    #[validate(custom(function = "validate_runner_key"))]
    pub runner_key: Option<String>,
    #[validate(
        custom(function = "validate_not_blank", message = "定时任务名称 name 不能为空"),
        custom(
            function = "validate_trimmed_max_64",
            message = "定时任务名称 name 长度不能超过 64 个字符"
        )
    )]
    pub name: Option<String>,
    #[validate(custom(
        function = "validate_trimmed_max_255",
        message = "定时任务说明 description 长度不能超过 255 个字符"
    ))]
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub schedule_type: Option<ScheduleType>,
    #[validate(range(min = 1, message = "调度间隔 interval_secs 必须大于 0"))]
    pub interval_secs: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[validate(custom(function = "validate_cron_expr"))]
    pub cron_expr: Option<Option<String>>,
}

#[derive(Debug, Serialize)]
pub struct TriggerScheduledTaskResponse {
    pub task_id: i64,
    pub task_name: String,
    pub runner_id: i64,
    pub runner_key: String,
    pub status: &'static str,
    pub message: String,
}

/// 规范化已通过校验的任务/运行函数标识符（去首尾空白并转小写）。
pub fn normalize_key_identifier(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

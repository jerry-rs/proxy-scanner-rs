use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::ScheduleRunner;
use crate::validate::{validate_not_blank, validate_trimmed_max_64, validate_trimmed_max_255};

/// 定时任务运行函数响应体（来源于 `schedule_runners` 表 + 运行时 `RunnerRegistry` 状态）。
#[derive(Debug, Serialize)]
pub struct ScheduleRunnerResponse {
    pub id: i64,
    pub runner_key: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    /// 对应 Rust 执行体是否已在运行时 `RunnerRegistry` 注册。
    pub available: bool,
    /// 当前绑定到该运行函数的定时任务数量。
    pub task_count: usize,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ScheduleRunnerResponse {
    pub fn from_model(model: ScheduleRunner, available: bool, task_count: usize) -> Self {
        Self {
            id: model.id,
            runner_key: model.runner_key,
            name: model.name,
            description: model.description,
            enabled: model.enabled,
            available,
            task_count,
            created_at: model.created_at,
            updated_at: model.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, Validate)]
pub struct UpdateScheduleRunnerRequest {
    #[validate(
        custom(function = "validate_not_blank", message = "运行函数名称 name 不能为空"),
        custom(
            function = "validate_trimmed_max_64",
            message = "运行函数名称 name 长度不能超过 64 个字符"
        )
    )]
    pub name: Option<String>,
    #[validate(custom(
        function = "validate_trimmed_max_255",
        message = "运行函数说明 description 长度不能超过 255 个字符"
    ))]
    pub description: Option<String>,
    pub enabled: Option<bool>,
}

use std::str::FromStr;

use jiff::{SignedDuration, Timestamp};
use jiff_cron::Schedule as CronSchedule;
use jiff_cron::jiff::tz::TimeZone as CronTimeZone;

use crate::db::retry_on_conflict;
use crate::error::{AppError, AppResult};
use crate::models::ScheduleTask;
use crate::models::schedule_task::{ScheduleType, TaskStatus};

const MAX_ERROR_CHARS: usize = 1024;

/// 创建定时任务的参数集合（调用前已完成单字段合法性校验）。
#[derive(Debug, Clone)]
pub struct CreateScheduleTaskConfig {
    pub runner_id: i64,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub schedule_type: ScheduleType,
    pub interval_secs: i64,
    pub cron_expr: Option<String>,
}

/// 更新定时任务配置的参数集合（调用前已完成单字段合法性校验）。
#[derive(Debug, Clone)]
pub struct UpdateScheduleTaskConfig {
    pub runner_id: Option<i64>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub schedule_type: Option<ScheduleType>,
    pub interval_secs: Option<i64>,
    /// 外层 `None` 表示未传该字段（保留原值）；`Some(None)` 表示清空；`Some(Some(expr))` 表示设置新表达式。
    pub cron_expr: Option<Option<String>>,
}

/// 启动期空表初始化写入一条默认定时任务（`fixed_delay` 模式）。
pub async fn seed_default_task(
    db: &toasty::Db,
    runner_id: i64,
    name: &str,
    description: &str,
    default_interval_secs: i64,
    initial_delay_secs: i64,
) -> toasty::Result<ScheduleTask> {
    let now = Timestamp::now();
    let initial_next_run = now
        .checked_add(SignedDuration::from_secs(initial_delay_secs.max(0)))
        .unwrap_or(now);

    let name = name.to_string();
    let description = description.to_string();

    retry_on_conflict(|| {
        let mut db = db.clone();
        let name = name.clone();
        let description = description.clone();
        async move {
            ScheduleTask::create()
                .runner_id(runner_id)
                .name(name)
                .description(description)
                .interval_secs(default_interval_secs.max(1))
                .next_run_at(initial_next_run)
                .exec(&mut db)
                .await
        }
    })
    .await
}

/// 启动期状态恢复：遍历 `schedule_tasks` 表中所有已有任务，
/// 重置异常中断遗留的 `running` 状态并补齐缺失的 `next_run_at`。
pub async fn recover_tasks_on_startup(db: &toasty::Db) -> toasty::Result<()> {
    let mut reader = db.clone();
    let existing_tasks = ScheduleTask::all().exec(&mut reader).await?;
    let now = Timestamp::now();

    for existing in existing_tasks {
        let needs_status_reset = existing.status == TaskStatus::Running;
        let needs_next_run = existing.enabled && existing.next_run_at.is_none();

        if !(needs_status_reset || needs_next_run) {
            continue;
        }

        let id = existing.id;
        let next_status = if needs_status_reset {
            TaskStatus::Idle
        } else {
            existing.status
        };
        let next_run = if existing.enabled {
            Some(existing.next_run_at.unwrap_or_else(|| {
                compute_next_run_for_mode(
                    existing.schedule_type,
                    existing.interval_secs,
                    existing.cron_expr.as_deref(),
                    now,
                    Some(now),
                )
            }))
        } else {
            None
        };

        retry_on_conflict(|| {
            let mut db = db.clone();
            async move {
                ScheduleTask::update_by_id(id)
                    .status(next_status)
                    .next_run_at(next_run)
                    .exec(&mut db)
                    .await
            }
        })
        .await?;
    }

    Ok(())
}

/// 创建新的定时任务并按调度模式初始化首次 `next_run_at`。
pub async fn create_task(
    db: &toasty::Db,
    mut input: CreateScheduleTaskConfig,
) -> AppResult<ScheduleTask> {
    input.cron_expr = normalize_cron_option(input.cron_expr);
    let now = Timestamp::now();
    let next_run_at = compute_initial_next_run(
        input.enabled,
        input.schedule_type,
        input.cron_expr.as_deref(),
        now,
    )
    .map_err(AppError::BadRequest)?;

    let created = retry_on_conflict(|| {
        let mut db = db.clone();
        let input = input.clone();
        async move {
            let mut builder = ScheduleTask::create()
                .runner_id(input.runner_id)
                .name(input.name)
                .description(input.description)
                .enabled(input.enabled)
                .schedule_type(input.schedule_type)
                .interval_secs(input.interval_secs.max(1));

            if let Some(expr) = input.cron_expr {
                builder = builder.cron_expr(expr);
            }
            if let Some(ts) = next_run_at {
                builder = builder.next_run_at(ts);
            }
            builder.exec(&mut db).await
        }
    })
    .await?;

    Ok(created)
}

/// 原子读-算-写更新定时任务配置（置于 MVCC 冲突重试内，避免与 `mark_task_finished` 并发造成计划时间覆盖）。
/// 返回 `Ok(None)` 表示任务 `id` 不存在；跨字段校验失败（如 Cron 模式缺少合法表达式）返回 `400 BadRequest`。
pub async fn update_task(
    db: &toasty::Db,
    id: i64,
    mut patch: UpdateScheduleTaskConfig,
) -> AppResult<Option<ScheduleTask>> {
    patch.cron_expr = patch.cron_expr.map(normalize_cron_option);
    let outcome = retry_on_conflict(|| {
        let mut db = db.clone();
        let patch = patch.clone();
        async move {
            let Some(current) = ScheduleTask::filter_by_id(id).first().exec(&mut db).await? else {
                return Ok(Ok(None));
            };

            let now = Timestamp::now();
            let current_schedule_type = current.schedule_type;
            let next_runner_id = patch.runner_id.unwrap_or(current.runner_id);
            let next_name = patch.name.unwrap_or(current.name);
            let next_description = patch.description.unwrap_or(current.description);
            let next_enabled = patch.enabled.unwrap_or(current.enabled);
            let next_schedule_type = patch.schedule_type.unwrap_or(current_schedule_type);
            let next_interval = patch.interval_secs.unwrap_or(current.interval_secs).max(1);
            let next_cron_expr = match patch.cron_expr {
                Some(explicit) => explicit,
                None => current.cron_expr.clone(),
            };

            let next_run_at = match compute_next_run_after_update(
                &TaskScheduleSnapshot {
                    enabled: current.enabled,
                    schedule_type: current_schedule_type,
                    interval_secs: current.interval_secs,
                    cron_expr: current.cron_expr.as_deref(),
                    last_finished_at: current.last_finished_at,
                    next_run_at: current.next_run_at,
                },
                &TaskScheduleTarget {
                    enabled: next_enabled,
                    schedule_type: next_schedule_type,
                    interval_secs: next_interval,
                    cron_expr: next_cron_expr.as_deref(),
                },
                now,
            ) {
                Ok(ts) => ts,
                Err(msg) => return Ok(Err(msg)),
            };

            ScheduleTask::update_by_id(id)
                .runner_id(next_runner_id)
                .name(next_name)
                .description(next_description)
                .enabled(next_enabled)
                .schedule_type(next_schedule_type)
                .interval_secs(next_interval)
                .cron_expr(next_cron_expr)
                .next_run_at(next_run_at)
                .exec(&mut db)
                .await?;

            let updated = ScheduleTask::filter_by_id(id).first().exec(&mut db).await?;
            Ok(Ok(updated))
        }
    })
    .await?;

    outcome.map_err(AppError::BadRequest)
}

/// 标记任务开始执行。
pub async fn mark_task_started(
    db: &toasty::Db,
    id: i64,
    started_at: Timestamp,
) -> toasty::Result<()> {
    retry_on_conflict(|| {
        let mut db = db.clone();
        async move {
            ScheduleTask::update_by_id(id)
                .status(TaskStatus::Running)
                .last_started_at(started_at)
                .exec(&mut db)
                .await
        }
    })
    .await
}

/// 标记任务执行完成（成功/失败），自动读取最新调度策略计算 `next_run_at` 并累加 `run_count`：
/// - `fixed_delay` 模式：`finished_at + interval_secs`（上一个任务完成后间隔指定秒数执行）；
/// - `cron` 模式：严格晚于 `finished_at` 的下一个 Cron 触发点。
pub async fn mark_task_finished(
    db: &toasty::Db,
    id: i64,
    finished_at: Timestamp,
    error: Option<String>,
) -> toasty::Result<()> {
    let error = error.map(|msg| truncate_chars(&msg, MAX_ERROR_CHARS));
    retry_on_conflict(|| {
        let mut db = db.clone();
        let error = error.clone();
        async move {
            let Some(current) = ScheduleTask::filter_by_id(id).first().exec(&mut db).await? else {
                return Ok(());
            };

            let next_status = if error.is_some() {
                TaskStatus::Failed
            } else {
                TaskStatus::Succeeded
            };
            let next_run_at = if current.enabled {
                Some(compute_next_run_for_mode(
                    current.schedule_type,
                    current.interval_secs,
                    current.cron_expr.as_deref(),
                    finished_at,
                    None,
                ))
            } else {
                None
            };
            let next_run_count = current.run_count.saturating_add(1);

            ScheduleTask::update_by_id(id)
                .status(next_status)
                .last_finished_at(finished_at)
                .run_count(next_run_count)
                .next_run_at(next_run_at)
                .last_error(error)
                .exec(&mut db)
                .await
        }
    })
    .await
}

/// 因优雅停机中断执行时，将任务状态恢复为空闲并保留原计划，不记录失败错误。
pub async fn mark_task_interrupted(db: &toasty::Db, id: i64) -> toasty::Result<()> {
    retry_on_conflict(|| {
        let mut db = db.clone();
        async move {
            ScheduleTask::update_by_id(id)
                .status(TaskStatus::Idle)
                .exec(&mut db)
                .await
        }
    })
    .await
}

/// 校验并规范化 Cron 表达式（支持 5 段 `分 时 日 月 周`、6/7 段带秒/年表达式及 `@hourly`/`@daily` 等别名）。
pub fn normalize_and_validate_cron(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Cron 表达式不能为空".to_string());
    }
    if trimmed.len() > 128 {
        return Err("Cron 表达式长度不能超过 128 个字符".to_string());
    }

    let normalized = collapse_whitespace(trimmed);
    let schedule = parse_cron_schedule(&normalized)?;
    if next_cron_after_in_tz(&schedule, Timestamp::now(), CronTimeZone::UTC).is_none() {
        return Err(format!(
            "Cron 表达式 '{normalized}' 没有合法的未来触发时间"
        ));
    }
    Ok(normalized)
}

fn normalize_cron_option(raw: Option<String>) -> Option<String> {
    let value = raw?;
    let normalized = collapse_whitespace(&value);
    (!normalized.is_empty()).then_some(normalized)
}

fn collapse_whitespace(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct TaskScheduleSnapshot<'a> {
    enabled: bool,
    schedule_type: ScheduleType,
    interval_secs: i64,
    cron_expr: Option<&'a str>,
    last_finished_at: Option<Timestamp>,
    next_run_at: Option<Timestamp>,
}

struct TaskScheduleTarget<'a> {
    enabled: bool,
    schedule_type: ScheduleType,
    interval_secs: i64,
    cron_expr: Option<&'a str>,
}

fn compute_initial_next_run(
    enabled: bool,
    schedule_type: ScheduleType,
    cron_expr: Option<&str>,
    now: Timestamp,
) -> Result<Option<Timestamp>, String> {
    match schedule_type {
        ScheduleType::Cron => {
            let Some(expr) = cron_expr.map(str::trim).filter(|s| !s.is_empty()) else {
                return Err("Cron 调度模式必须提供合法的 cron_expr 表达式".to_string());
            };
            let parsed = parse_cron_schedule(expr)?;
            if !enabled {
                return Ok(None);
            }
            let next_ts = next_cron_after(&parsed, now)
                .ok_or_else(|| format!("Cron 表达式 '{expr}' 无法计算下一次触发时间"))?;
            Ok(Some(next_ts))
        }
        ScheduleType::FixedDelay => {
            if enabled {
                Ok(Some(now))
            } else {
                Ok(None)
            }
        }
    }
}

fn compute_next_run_after_update(
    prev: &TaskScheduleSnapshot<'_>,
    next: &TaskScheduleTarget<'_>,
    now: Timestamp,
) -> Result<Option<Timestamp>, String> {
    match next.schedule_type {
        ScheduleType::Cron => {
            let Some(expr) = next.cron_expr.map(str::trim).filter(|s| !s.is_empty()) else {
                return Err("Cron 调度模式必须提供合法的 cron_expr 表达式".to_string());
            };
            let parsed = parse_cron_schedule(expr)?;

            if !next.enabled {
                return Ok(None);
            }

            let schedule_changed = !prev.enabled
                || prev.schedule_type != ScheduleType::Cron
                || prev.cron_expr != Some(expr)
                || prev.next_run_at.is_none();

            if schedule_changed {
                let next_ts = next_cron_after(&parsed, now).ok_or_else(|| {
                    format!("Cron 表达式 '{expr}' 无法计算下一次触发时间")
                })?;
                return Ok(Some(next_ts));
            }

            Ok(prev.next_run_at)
        }
        ScheduleType::FixedDelay => {
            if !next.enabled {
                return Ok(None);
            }

            let schedule_changed = !prev.enabled
                || prev.schedule_type != ScheduleType::FixedDelay
                || next.interval_secs != prev.interval_secs;

            if schedule_changed {
                let next_ts = match prev.last_finished_at {
                    Some(last_finished) => {
                        let computed = last_finished
                            .checked_add(SignedDuration::from_secs(next.interval_secs.max(1)))
                            .unwrap_or(Timestamp::MAX);
                        if computed < now { now } else { computed }
                    }
                    None => now,
                };
                return Ok(Some(next_ts));
            }

            Ok(prev.next_run_at.or(Some(now)))
        }
    }
}

fn compute_next_run_for_mode(
    schedule_type: ScheduleType,
    interval_secs: i64,
    cron_expr: Option<&str>,
    reference_time: Timestamp,
    interval_fallback_override: Option<Timestamp>,
) -> Timestamp {
    if schedule_type == ScheduleType::Cron {
        match cron_expr.and_then(|raw| parse_cron_schedule(raw).ok()) {
            Some(schedule) => {
                if let Some(next_ts) = next_cron_after(&schedule, reference_time) {
                    return next_ts;
                }
                tracing::error!(
                    cron_expr = ?cron_expr,
                    "cron schedule produced no future trigger time; falling back to interval_secs"
                );
            }
            None => {
                tracing::error!(
                    cron_expr = ?cron_expr,
                    "invalid cron_expr stored on cron scheduled task; falling back to interval_secs"
                );
            }
        }
    }

    interval_fallback_override.unwrap_or_else(|| {
        reference_time
            .checked_add(SignedDuration::from_secs(interval_secs.max(1)))
            .unwrap_or(Timestamp::MAX)
    })
}

fn parse_cron_schedule(raw: &str) -> Result<CronSchedule, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Cron 表达式不能为空".to_string());
    }

    let expanded = match trimmed.to_ascii_lowercase().as_str() {
        "@yearly" | "@annually" => "0 0 0 1 1 *".to_string(),
        "@monthly" => "0 0 0 1 * *".to_string(),
        "@weekly" => "0 0 0 * * SUN".to_string(),
        "@daily" | "@midnight" => "0 0 0 * * *".to_string(),
        "@hourly" => "0 0 * * * *".to_string(),
        _ => {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            match parts.len() {
                // 标准 5 段（分 时 日 月 周）自动补齐前导秒位 0 适配 jiff-cron
                5 => format!("0 {}", parts.join(" ")),
                6 | 7 => parts.join(" "),
                _ => {
                    return Err(format!(
                        "Cron 表达式 '{trimmed}' 格式无效：支持 5 段（分 时 日 月 周）或 6/7 段（秒 分 时 日 月 周 [年]）"
                    ));
                }
            }
        }
    };

    CronSchedule::from_str(&expanded)
        .map_err(|err| format!("Cron 表达式 '{trimmed}' 解析失败: {err}"))
}

fn next_cron_after(schedule: &CronSchedule, after: Timestamp) -> Option<Timestamp> {
    next_cron_after_in_tz(schedule, after, CronTimeZone::system())
}

fn next_cron_after_in_tz(
    schedule: &CronSchedule,
    after: Timestamp,
    tz: CronTimeZone,
) -> Option<Timestamp> {
    let cron_ts = jiff_cron::jiff::Timestamp::new(after.as_second(), after.subsec_nanosecond())
        .ok()?;
    let after_zoned = cron_ts.to_zoned(tz);
    let next_zoned = schedule.after(after_zoned).next()?;
    let next_ts = next_zoned.timestamp();
    Timestamp::new(next_ts.as_second(), next_ts.subsec_nanosecond()).ok()
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests {
    use jiff::{SignedDuration, Timestamp};

    use super::{
        TaskScheduleSnapshot, TaskScheduleTarget, ScheduleType, compute_next_run_after_update,
        compute_next_run_for_mode,
    };

    #[test]
    fn compute_next_run_after_update_handles_interval_and_cron_modes() {
        let now = Timestamp::now();
        let ten_secs_ago = now.checked_sub(SignedDuration::from_secs(10)).unwrap();
        let two_mins_ago = now.checked_sub(SignedDuration::from_secs(120)).unwrap();
        let existing_next = now.checked_add(SignedDuration::from_secs(50)).unwrap();

        // 1. 禁用时始终清空 next_run_at
        assert_eq!(
            compute_next_run_after_update(
                &TaskScheduleSnapshot {
                    enabled: true,
                    schedule_type: ScheduleType::FixedDelay,
                    interval_secs: 60,
                    cron_expr: None,
                    last_finished_at: Some(ten_secs_ago),
                    next_run_at: Some(existing_next),
                },
                &TaskScheduleTarget {
                    enabled: false,
                    schedule_type: ScheduleType::FixedDelay,
                    interval_secs: 60,
                    cron_expr: None,
                },
                now,
            ),
            Ok(None)
        );

        // 2. fixed_delay 模式暂停后重新启用：已超过间隔 -> 立即执行 (now)
        assert_eq!(
            compute_next_run_after_update(
                &TaskScheduleSnapshot {
                    enabled: false,
                    schedule_type: ScheduleType::FixedDelay,
                    interval_secs: 60,
                    cron_expr: None,
                    last_finished_at: Some(two_mins_ago),
                    next_run_at: None,
                },
                &TaskScheduleTarget {
                    enabled: true,
                    schedule_type: ScheduleType::FixedDelay,
                    interval_secs: 60,
                    cron_expr: None,
                },
                now,
            ),
            Ok(Some(now))
        );

        // 3. fixed_delay 模式暂停后重新启用：未超过间隔 -> 等待剩余时间
        assert_eq!(
            compute_next_run_after_update(
                &TaskScheduleSnapshot {
                    enabled: false,
                    schedule_type: ScheduleType::FixedDelay,
                    interval_secs: 60,
                    cron_expr: None,
                    last_finished_at: Some(ten_secs_ago),
                    next_run_at: None,
                },
                &TaskScheduleTarget {
                    enabled: true,
                    schedule_type: ScheduleType::FixedDelay,
                    interval_secs: 60,
                    cron_expr: None,
                },
                now,
            ),
            Ok(Some(
                ten_secs_ago.checked_add(SignedDuration::from_secs(60)).unwrap()
            ))
        );

        // 4. 切换到 cron 模式但未提供 cron_expr -> 报错
        assert!(
            compute_next_run_after_update(
                &TaskScheduleSnapshot {
                    enabled: true,
                    schedule_type: ScheduleType::FixedDelay,
                    interval_secs: 60,
                    cron_expr: None,
                    last_finished_at: Some(ten_secs_ago),
                    next_run_at: Some(existing_next),
                },
                &TaskScheduleTarget {
                    enabled: true,
                    schedule_type: ScheduleType::Cron,
                    interval_secs: 60,
                    cron_expr: None,
                },
                now,
            )
            .is_err()
        );

        // 5. 切换到合法 cron 模式 -> 计算严格晚于 now 的触发时间
        let cron_next = compute_next_run_after_update(
            &TaskScheduleSnapshot {
                enabled: true,
                schedule_type: ScheduleType::FixedDelay,
                interval_secs: 60,
                cron_expr: None,
                last_finished_at: Some(ten_secs_ago),
                next_run_at: Some(existing_next),
            },
            &TaskScheduleTarget {
                enabled: true,
                schedule_type: ScheduleType::Cron,
                interval_secs: 60,
                cron_expr: Some("*/5 * * * *"),
            },
            now,
        )
        .unwrap()
        .unwrap();
        assert!(cron_next > now);

        // 6. 仅修改名称/描述（cron 表达式未变）-> 保留原 next_run_at
        assert_eq!(
            compute_next_run_after_update(
                &TaskScheduleSnapshot {
                    enabled: true,
                    schedule_type: ScheduleType::Cron,
                    interval_secs: 60,
                    cron_expr: Some("*/5 * * * *"),
                    last_finished_at: Some(ten_secs_ago),
                    next_run_at: Some(cron_next),
                },
                &TaskScheduleTarget {
                    enabled: true,
                    schedule_type: ScheduleType::Cron,
                    interval_secs: 60,
                    cron_expr: Some("*/5 * * * *"),
                },
                now,
            ),
            Ok(Some(cron_next))
        );

        // 7. 完成后按 cron 模式计算下一次触发点严格晚于完成时间
        let finished_next = compute_next_run_for_mode(
            ScheduleType::Cron,
            60,
            Some("*/30 * * * * *"),
            now,
            None,
        );
        assert!(finished_next > now);
        assert!(finished_next <= now.checked_add(SignedDuration::from_secs(30)).unwrap());
    }

    #[test]
    fn jiff_cron_wrapper_supports_five_six_field_aliases_tz_and_validation() {
        use jiff_cron::jiff::tz::{Offset, TimeZone};

        use super::{next_cron_after_in_tz, normalize_and_validate_cron, parse_cron_schedule};

        let utc = TimeZone::UTC;
        let base: Timestamp = "2026-05-10T10:02:15Z".parse().unwrap();

        // 5 段每 5 分钟
        let sched5 = parse_cron_schedule("*/5 * * * *").unwrap();
        assert_eq!(
            next_cron_after_in_tz(&sched5, base, utc.clone()).unwrap(),
            "2026-05-10T10:05:00Z".parse::<Timestamp>().unwrap()
        );

        // 6 段每 30 秒
        let sched6 = parse_cron_schedule("*/30 * * * * *").unwrap();
        assert_eq!(
            next_cron_after_in_tz(&sched6, base, utc.clone()).unwrap(),
            "2026-05-10T10:02:30Z".parse::<Timestamp>().unwrap()
        );

        // @daily 别名
        let daily = parse_cron_schedule("@daily").unwrap();
        assert_eq!(
            next_cron_after_in_tz(&daily, base, utc.clone()).unwrap(),
            "2026-05-11T00:00:00Z".parse::<Timestamp>().unwrap()
        );

        // 东八区 03:00 -> UTC 前一天 19:00
        let plus8 = TimeZone::fixed(Offset::from_seconds(8 * 3600).unwrap());
        let daily3 = parse_cron_schedule("0 3 * * *").unwrap();
        let before3: Timestamp = "2026-05-10T18:30:00Z".parse().unwrap();
        assert_eq!(
            next_cron_after_in_tz(&daily3, before3, plus8).unwrap(),
            "2026-05-10T19:00:00Z".parse::<Timestamp>().unwrap()
        );

        // 闰年 2 月 29 日
        let leap = parse_cron_schedule("0 0 29 2 *").unwrap();
        let after_2026: Timestamp = "2026-03-01T00:00:00Z".parse().unwrap();
        assert_eq!(
            next_cron_after_in_tz(&leap, after_2026, utc).unwrap(),
            "2028-02-29T00:00:00Z".parse::<Timestamp>().unwrap()
        );

        // 非法表达式与不可满足日期校验
        assert!(normalize_and_validate_cron("").is_err());
        assert!(normalize_and_validate_cron("* * *").is_err());
        assert!(normalize_and_validate_cron("0 0 31 2 *").is_err());
        assert_eq!(
            normalize_and_validate_cron("  */5   * * * * ").unwrap(),
            "*/5 * * * *"
        );
    }
}

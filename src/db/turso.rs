use std::future::Future;
use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use rand::Rng;
use toasty::db::Driver;
use toasty_driver_turso::Turso;

const MAX_CONFLICT_RETRIES: usize = 8;
const INITIAL_BACKOFF_MS: u64 = 15;
const MAX_BACKOFF_MS: u64 = 500;

/// 初始化 Turso + Toasty 数据库，启用 MVCC `concurrent_writes()` 并执行嵌入式迁移。
pub async fn init_db(database_url: &str) -> anyhow::Result<toasty::Db> {
    let driver = Turso::new(database_url)
        .with_context(|| format!("解析 DATABASE_URL 失败: {database_url}"))?
        .concurrent_writes();

    let resolved_url = driver.url();
    if let Some(path_str) = resolved_url.strip_prefix("turso:")
        && path_str != ":memory:"
        && !path_str.starts_with("//")
    {
        let path = Path::new(path_str);
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("创建数据库目录失败: {}", parent.display()))?;
        }
    }

    let db = toasty::Db::builder()
        .models(toasty::models!(crate::*))
        .build(driver)
        .await
        .context("构建 Toasty 数据库连接池失败")?;

    let report = toasty::embed_migrations!()
        .apply(&db)
        .await
        .context("执行 Toasty 数据库迁移（migrations）失败")?;
    tracing::info!(
        applied = report.applied(),
        skipped = report.skipped(),
        "Toasty database migrations synchronized"
    );

    Ok(db)
}

/// Turso MVCC `concurrent_writes()` 写冲突退避重试辅助函数（指数退避 + 随机抖动）。
pub async fn retry_on_conflict<T, F, Fut>(mut op: F) -> toasty::Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = toasty::Result<T>>,
{
    let mut backoff_ms = INITIAL_BACKOFF_MS;

    for attempt in 0..=MAX_CONFLICT_RETRIES {
        match op().await {
            Ok(val) => return Ok(val),
            Err(err) if err.is_serialization_failure() && attempt < MAX_CONFLICT_RETRIES => {
                let jitter_ms = rand::rng().random_range(0..=backoff_ms);
                let sleep_ms = (backoff_ms + jitter_ms).min(MAX_BACKOFF_MS);
                tracing::debug!(
                    attempt = attempt + 1,
                    sleep_ms,
                    error = %err,
                    "MVCC serialization conflict detected, retrying with jittered backoff"
                );
                tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
                backoff_ms = (backoff_ms * 2).min(MAX_BACKOFF_MS);
            }
            Err(err) => return Err(err),
        }
    }

    unreachable!("loop always returns on final attempt")
}

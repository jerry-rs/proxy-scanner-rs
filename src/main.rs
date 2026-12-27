mod cli;
mod config;
mod db;
mod error;
mod extractor;
mod features;
mod health;
mod models;
mod router;
mod state;
mod validate;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use clap::Parser;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;

use crate::cli::{Cli, Command};
use crate::config::Config;
use crate::state::AppState;

#[tokio::main(worker_threads = 8)]
async fn main() -> anyhow::Result<()> {

    let dotenv_err = dotenvy::dotenv().err();

    let cli = Cli::parse();
    init_tracing();

    if let Some(err) = dotenv_err {
        if matches!(&err, dotenvy::Error::Io(io) if io.kind() == std::io::ErrorKind::NotFound) {
            tracing::debug!("未发现 .env 文件，将使用系统环境变量配置");
        } else {
            tracing::warn!(error = %err, "加载 .env 文件失败，将使用系统环境变量配置");
        }
    }

    // 支持运维子命令（`healthcheck`）
    if let Some(Command::Healthcheck { url }) = cli.command {
        health::run_healthcheck(&url).await?;
        return Ok(());
    }

    // 启动期 fail-fast 配置校验，拆分运行期配置与一次性初始化配置
    let (config, bootstrap_config) =
        Config::from_args(cli.config).context("应用配置校验失败")?;
    let config = Arc::new(config);

    // 初始化 Turso + Toasty 数据库并执行嵌入式迁移
    let db = db::init_db(&config.database_url).await?;

    // 执行 Bootstrap 初始化（默认管理员账号、默认代理软件/测速网址与内置定时任务）
    db::bootstrap(&db, bootstrap_config, features::auth::hash_password).await?;

    let shutdown = CancellationToken::new();
    let state = AppState::new(db, Arc::clone(&config), shutdown.clone());
    registry(&state);
    let bg_handles = spawn_background_tasks(state.clone());
    let app = router::build_app(state);

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("监听地址 {} 失败", config.bind_addr))?;

    tracing::info!(
        bind_addr = %config.bind_addr,
        database_url = %config.database_url,
        "proxy-scanner-rs server listening"
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(wait_for_shutdown_signal(shutdown.clone()))
    .await
    .context("Axum HTTP 服务运行异常")?;

    // 确保所有后台任务收到停机信号并等待其优雅退出
    shutdown.cancel();
    if tokio::time::timeout(Duration::from_secs(10), async {
        for handle in bg_handles {
            if let Err(err) = handle.await {
                tracing::warn!(error = ?err, "background task join error during shutdown");
            }
        }
    })
    .await
    .is_err()
    {
        tracing::warn!("timed out waiting for background tasks to finish during shutdown");
    }

    tracing::info!("proxy-scanner-rs server stopped gracefully");
    Ok(())
}

fn registry(state: &AppState) {
    features::schedules::register_builtin_runners(&state.runner_registry);
}

fn spawn_background_tasks(state: AppState) -> Vec<JoinHandle<()>> {
    vec![features::schedules::spawn_scheduler_task(state)]
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(concat!(env!("CARGO_CRATE_NAME"), "=info,tower_http=info"))
    });

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_line_number(true)
        .with_ansi_sanitization(true)
        .init();
}

async fn wait_for_shutdown_signal(shutdown: CancellationToken) {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %err, "failed to install Ctrl+C handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(err) => {
                tracing::error!(error = %err, "failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {
            tracing::info!("received SIGINT (Ctrl+C), initiating graceful shutdown");
        }
        () = terminate => {
            tracing::info!("received SIGTERM, initiating graceful shutdown");
        }
    }

    shutdown.cancel();
}

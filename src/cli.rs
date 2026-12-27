use std::convert::Infallible;
use std::net::SocketAddr;

use clap::{Args, Parser, Subcommand};
use validator::Validate;

use crate::validate::validate_not_blank;

pub(crate) const DEFAULT_JWT_SECRET: &str =
    "change-me-to-a-strong-random-secret-key-at-least-32-chars";

/// 命令行入口定义（同时支持子命令、命令行参数与环境变量）。
#[derive(Debug, Parser)]
#[command(
    name = "proxy-scanner-rs",
    version,
    about = "高性能局域网 Clash 代理扫描与多目标测速服务"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    #[command(flatten)]
    pub config: ConfigArgs,
}

/// 支持的运维子命令。
#[derive(Debug, Subcommand)]
pub enum Command {
    /// 探测服务健康状态（供 Docker HEALTHCHECK / 运维脚本调用）
    Healthcheck {
        /// 健康检查接口 URL
        #[arg(long, default_value = "http://127.0.0.1:8080/api/v1/health")]
        url: String,
    },
}

/// 原始启动配置参数（由 `clap` 从命令行与环境变量加载，再由 `validator` 执行校验）。
#[derive(Debug, Clone, Args, Validate)]
pub struct ConfigArgs {
    /// HTTP 服务监听地址
    #[arg(long, env = "BIND_ADDR", default_value = "0.0.0.0:8080")]
    pub bind_addr: SocketAddr,

    /// Turso 数据库连接地址
    #[arg(
        long,
        env = "DATABASE_URL",
        default_value = "turso:./data/proxy_scanner.db"
    )]
    #[validate(custom(function = "validate_not_blank", message = "DATABASE_URL 不能为空"))]
    pub database_url: String,

    #[command(flatten)]
    #[validate(nested)]
    pub auth: AuthArgs,

    #[command(flatten)]
    #[validate(nested)]
    pub governor: GovernorArgs,

    #[command(flatten)]
    #[validate(nested)]
    pub schedule: ScheduleArgs,
}

/// 用户认证与初始管理员原始配置参数。
#[derive(Debug, Clone, Args, Validate)]
pub struct AuthArgs {
    /// JWT 签名密钥（至少 32 字节；未设置或留空时使用内置默认密钥并打印告警）
    #[arg(
        long,
        env = "JWT_SECRET",
        default_value = DEFAULT_JWT_SECRET,
        hide_default_value = true,
        hide_env_values = true,
        value_parser = parse_jwt_secret
    )]
    #[validate(length(min = 32, message = "JWT_SECRET 长度不足，要求至少 32 个字符"))]
    pub jwt_secret: String,

    /// JWT 令牌有效期（秒）
    #[arg(long, env = "JWT_EXPIRES_IN_SECS", default_value_t = 21_600)]
    #[validate(range(min = 1, message = "JWT_EXPIRES_IN_SECS 必须大于 0"))]
    pub jwt_expires_in_secs: u64,

    /// 初始管理员用户名
    #[arg(long, env = "ADMIN_USERNAME", default_value = "admin")]
    #[validate(custom(function = "validate_not_blank", message = "ADMIN_USERNAME 不能为空"))]
    pub admin_username: String,

    /// 初始管理员密码（至少 6 个字符）
    #[arg(
        long,
        env = "ADMIN_PASSWORD",
        default_value = "admin123456",
        hide_env_values = true
    )]
    #[validate(length(min = 6, message = "ADMIN_PASSWORD 长度不能少于 6 个字符"))]
    pub admin_password: String,

    /// 是否允许公开注册新账号（默认关闭，防止局域网未授权注册）
    #[arg(long, env = "ALLOW_REGISTRATION", default_value_t = false)]
    pub allow_registration: bool,
}

/// `tower_governor` 全局限流原始配置参数（基于 GCRA 令牌桶算法，按客户端 IP 维度限流）。
#[derive(Debug, Clone, Args, Validate)]
pub struct GovernorArgs {
    /// 单客户端 IP 每秒稳定补充请求数（req/s，转换为 `GovernorConfigBuilder::period`）
    #[arg(long, env = "RATE_LIMIT_PER_SEC", default_value_t = 20)]
    #[validate(range(min = 1, max = 10_000, message = "RATE_LIMIT_PER_SEC 必须在 1..=10000 之间"))]
    pub rate_limit_per_sec: u32,

    /// 单客户端 IP 允许的最大突发请求数（对应 `GovernorConfigBuilder::burst_size`）
    #[arg(long, env = "RATE_LIMIT_BURST", default_value_t = 100)]
    #[validate(range(min = 1, max = 100_000, message = "RATE_LIMIT_BURST 必须在 1..=100000 之间"))]
    pub rate_limit_burst: u32,

    /// 定期清理过期 IP 限流状态的间隔（秒，调用 `retain_recent` + `shrink_to_fit`）
    #[arg(
        long,
        env = "RATE_LIMIT_CLEANUP_INTERVAL_SECS",
        default_value_t = 60
    )]
    #[validate(range(
        min = 1,
        max = 86_400,
        message = "RATE_LIMIT_CLEANUP_INTERVAL_SECS 必须在 1..=86400 之间"
    ))]
    pub rate_limit_cleanup_interval_secs: u64,
}

/// 定时调度任务原始配置参数（涵盖网段扫描与多目标测速）。
#[derive(Debug, Clone, Args, Validate)]
pub struct ScheduleArgs {
    /// 默认代理网段扫描任务执行间隔（秒，默认 10800 = 3 小时）
    #[arg(long, env = "SCAN_POLL_INTERVAL_SECS", default_value_t = 10_800)]
    #[validate(range(min = 1, message = "SCAN_POLL_INTERVAL_SECS 必须大于 0"))]
    pub scan_poll_interval_secs: u64,

    /// 网段扫描最大并发探测数
    #[arg(long, env = "SCAN_MAX_CONCURRENCY", default_value_t = 256)]
    #[validate(range(min = 1, message = "SCAN_MAX_CONCURRENCY 必须大于 0"))]
    pub scan_max_concurrency: usize,

    /// TCP 连接探测超时时间（毫秒）
    #[arg(long, env = "SCAN_TCP_TIMEOUT_MS", default_value_t = 500)]
    #[validate(range(
        min = 100,
        max = 10_000,
        message = "SCAN_TCP_TIMEOUT_MS 必须在 100..=10000 毫秒范围内"
    ))]
    pub scan_tcp_timeout_ms: u64,

    /// 代理协议握手验证超时时间（毫秒）
    #[arg(long, env = "SCAN_VERIFY_TIMEOUT_MS", default_value_t = 3_000)]
    #[validate(range(
        min = 500,
        max = 30_000,
        message = "SCAN_VERIFY_TIMEOUT_MS 必须在 500..=30000 毫秒范围内"
    ))]
    pub scan_verify_timeout_ms: u64,

    /// 默认代理节点测速任务执行间隔（秒，默认 180 = 3 分钟）
    #[arg(long, env = "SPEED_TEST_INTERVAL_SECS", default_value_t = 180)]
    #[validate(range(min = 1, message = "SPEED_TEST_INTERVAL_SECS 必须大于 0"))]
    pub speed_test_interval_secs: u64,

    /// 多目标测速最大并发数
    #[arg(long, env = "SPEED_TEST_MAX_CONCURRENCY", default_value_t = 16)]
    #[validate(range(min = 1, message = "SPEED_TEST_MAX_CONCURRENCY 必须大于 0"))]
    pub speed_test_max_concurrency: usize,
}

fn parse_jwt_secret(raw: &str) -> Result<String, Infallible> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(DEFAULT_JWT_SECRET.to_string())
    } else {
        Ok(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::{Cli, Command};

    #[test]
    fn healthcheck_subcommand_parses_default_and_custom_url() {
        let default_cli = Cli::try_parse_from(["proxy-scanner-rs", "healthcheck"])
            .expect("default healthcheck should parse");
        assert!(matches!(
            default_cli.command,
            Some(Command::Healthcheck { ref url }) if url == "http://127.0.0.1:8080/api/v1/health"
        ));

        let custom_cli = Cli::try_parse_from([
            "proxy-scanner-rs",
            "healthcheck",
            "--url",
            "http://127.0.0.1:9090/api/v1/health",
        ])
        .expect("custom healthcheck should parse");
        assert!(matches!(
            custom_cli.command,
            Some(Command::Healthcheck { ref url }) if url == "http://127.0.0.1:9090/api/v1/health"
        ));
    }
}

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, bail};
use jsonwebtoken::{DecodingKey, EncodingKey};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use validator::Validate;

use crate::cli::{ConfigArgs, DEFAULT_JWT_SECRET};
use crate::error::format_validation_errors;

/// 应用运行期全局配置，在启动期经 `clap` 解析与 `validator` fail-fast 校验后生成。
#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub auth: AuthConfig,
    pub governor: GovernorConfig,
    pub schedule: ScheduleConfig,
}

/// 启动期一次性初始化配置（仅用于 `db::bootstrap`，执行完毕即释放，不长期驻留 `AppState`）。
pub struct BootstrapConfig {
    pub admin_username: String,
    pub admin_password: String,
    pub scan_poll_interval: Duration,
    pub speed_test_interval: Duration,
}

impl std::fmt::Debug for BootstrapConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BootstrapConfig")
            .field("admin_username", &self.admin_username)
            .field("scan_poll_interval", &self.scan_poll_interval)
            .field("speed_test_interval", &self.speed_test_interval)
            .finish_non_exhaustive()
    }
}

/// 运行期认证配置（内置预编译 JWT 签名/验签密钥、令牌有效期与公开注册开关）。
#[derive(Clone)]
pub struct AuthConfig {
    pub encoding_key: EncodingKey,
    pub decoding_key: DecodingKey,
    pub jwt_expires_in_secs: u64,
    pub allow_registration: bool,
}

impl std::fmt::Debug for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthConfig")
            .field("jwt_expires_in_secs", &self.jwt_expires_in_secs)
            .field("allow_registration", &self.allow_registration)
            .finish_non_exhaustive()
    }
}

impl AuthConfig {
    pub fn new(
        jwt_secret: &str,
        jwt_expires_in_secs: u64,
        allow_registration: bool,
    ) -> anyhow::Result<Self> {
        let encoding_key = EncodingKey::from_secret(jwt_secret.as_bytes())
            .context("初始化 JWT EncodingKey 失败")?;
        let decoding_key = DecodingKey::from_secret(jwt_secret.as_bytes())
            .context("初始化 JWT DecodingKey 失败")?;
        Ok(Self {
            encoding_key,
            decoding_key,
            jwt_expires_in_secs,
            allow_registration,
        })
    }
}

/// `tower_governor` 全局限流配置（直接对齐 `GovernorConfigBuilder` 语义）。
#[derive(Debug, Clone, Copy)]
pub struct GovernorConfig {
    /// 补充单个令牌的时间间隔（对应 `GovernorConfigBuilder::period`）。
    pub period: Duration,
    /// 令牌桶最大突发容量（对应 `GovernorConfigBuilder::burst_size`）。
    pub burst_size: u32,
    /// 定期调用 `retain_recent` + `shrink_to_fit` 清理过期 IP 状态的间隔。
    pub cleanup_interval: Duration,
}

impl GovernorConfig {
    /// 按每秒补充速率、突发上限与清理间隔构建 `GovernorConfig`。
    pub fn from_per_second(per_second: u32, burst_size: u32, cleanup_interval: Duration) -> Self {
        Self {
            period: Duration::from_secs(1) / per_second.max(1),
            burst_size: burst_size.max(1),
            cleanup_interval: cleanup_interval.max(Duration::from_secs(1)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScheduleConfig {
    pub scan_max_concurrency: usize,
    pub scan_tcp_timeout: Duration,
    pub scan_verify_timeout: Duration,
    pub speed_test_max_concurrency: usize,
    speed_test_semaphore: Arc<Semaphore>,
}

impl ScheduleConfig {
    pub fn new(
        scan_max_concurrency: usize,
        scan_tcp_timeout: Duration,
        scan_verify_timeout: Duration,
        speed_test_max_concurrency: usize,
    ) -> Self {
        let limit = speed_test_max_concurrency.max(1);
        Self {
            scan_max_concurrency,
            scan_tcp_timeout,
            scan_verify_timeout,
            speed_test_max_concurrency: limit,
            speed_test_semaphore: Arc::new(Semaphore::new(limit)),
        }
    }

    /// 获取全局测速并发许可（跨多条测速任务实例共享同一并发上限）。
    pub async fn acquire_speed_test_permit(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.speed_test_semaphore)
            .acquire_owned()
            .await
            .ok()
    }
}

impl Config {
    /// 校验原始启动参数，拆分为运行期 `Config` 与启动期一次性 `BootstrapConfig`。
    pub fn from_args(args: ConfigArgs) -> anyhow::Result<(Self, BootstrapConfig)> {
        if let Err(errors) = args.validate() {
            bail!("{}", format_validation_errors(&errors));
        }

        if args.auth.jwt_secret == DEFAULT_JWT_SECRET {
            tracing::warn!(
                "未设置环境变量 JWT_SECRET，使用默认密钥（生产环境建议显式设置至少 32 字节的随机密钥）"
            );
        }

        let config = Self {
            bind_addr: args.bind_addr,
            database_url: args.database_url.trim().to_string(),
            auth: AuthConfig::new(
                &args.auth.jwt_secret,
                args.auth.jwt_expires_in_secs,
                args.auth.allow_registration,
            )?,
            governor: GovernorConfig::from_per_second(
                args.governor.rate_limit_per_sec,
                args.governor.rate_limit_burst,
                Duration::from_secs(args.governor.rate_limit_cleanup_interval_secs),
            ),
            schedule: ScheduleConfig::new(
                args.schedule.scan_max_concurrency,
                Duration::from_millis(args.schedule.scan_tcp_timeout_ms),
                Duration::from_millis(args.schedule.scan_verify_timeout_ms),
                args.schedule.speed_test_max_concurrency,
            ),
        };

        let bootstrap = BootstrapConfig {
            admin_username: args.auth.admin_username.trim().to_string(),
            admin_password: args.auth.admin_password,
            scan_poll_interval: Duration::from_secs(args.schedule.scan_poll_interval_secs),
            speed_test_interval: Duration::from_secs(args.schedule.speed_test_interval_secs),
        };

        Ok((config, bootstrap))
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::time::Duration;

    use clap::Parser;

    use crate::cli::{Cli, DEFAULT_JWT_SECRET};

    use super::Config;

    #[test]
    fn cli_parses_defaults_and_overrides() {
        let cli = Cli::try_parse_from([
            "proxy-scanner-rs",
            "--bind-addr",
            "127.0.0.1:9090",
            "--database-url",
            "turso::memory:",
            "--jwt-secret",
            "0123456789abcdef0123456789abcdef",
            "--jwt-expires-in-secs",
            "7200",
            "--admin-username",
            " root ",
            "--admin-password",
            "secret123",
            "--allow-registration",
            "--rate-limit-per-sec",
            "50",
            "--rate-limit-burst",
            "200",
            "--rate-limit-cleanup-interval-secs",
            "120",
            "--scan-poll-interval-secs",
            "45",
            "--scan-max-concurrency",
            "128",
            "--scan-tcp-timeout-ms",
            "800",
            "--scan-verify-timeout-ms",
            "4000",
            "--speed-test-interval-secs",
            "600",
            "--speed-test-max-concurrency",
            "8",
        ])
        .expect("valid CLI arguments should parse");

        assert!(cli.command.is_none());
        let (config, bootstrap) =
            Config::from_args(cli.config).expect("valid config should pass validation");
        assert_eq!(
            config.bind_addr,
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 9090)
        );
        assert_eq!(config.database_url, "turso::memory:");
        assert_eq!(config.auth.jwt_expires_in_secs, 7200);
        assert!(config.auth.allow_registration);
        assert_eq!(config.governor.period, Duration::from_millis(20));
        assert_eq!(config.governor.burst_size, 200);
        assert_eq!(config.governor.cleanup_interval, Duration::from_secs(120));
        assert_eq!(config.schedule.scan_max_concurrency, 128);
        assert_eq!(config.schedule.scan_tcp_timeout, Duration::from_millis(800));
        assert_eq!(
            config.schedule.scan_verify_timeout,
            Duration::from_millis(4000)
        );
        assert_eq!(config.schedule.speed_test_max_concurrency, 8);
        assert_eq!(bootstrap.admin_username, "root");
        assert_eq!(bootstrap.admin_password, "secret123");
        assert_eq!(bootstrap.scan_poll_interval, Duration::from_secs(45));
        assert_eq!(bootstrap.speed_test_interval, Duration::from_secs(600));
    }

    #[test]
    fn unset_or_blank_jwt_secret_falls_back_to_default() {
        let unset_cli = Cli::try_parse_from(["proxy-scanner-rs"])
            .expect("default args without jwt secret should parse");
        assert_eq!(unset_cli.config.auth.jwt_secret, DEFAULT_JWT_SECRET);
        Config::from_args(unset_cli.config).expect("default jwt secret should pass validation");

        let blank_cli = Cli::try_parse_from(["proxy-scanner-rs", "--jwt-secret", "   "])
            .expect("blank jwt secret should parse");
        assert_eq!(blank_cli.config.auth.jwt_secret, DEFAULT_JWT_SECRET);
        Config::from_args(blank_cli.config).expect("blank jwt secret should fall back");
    }

    #[test]
    fn validator_rejects_invalid_config_values() {
        let cases = [
            (
                vec!["proxy-scanner-rs", "--database-url", "   "],
                "DATABASE_URL 不能为空",
            ),
            (
                vec!["proxy-scanner-rs", "--jwt-secret", "too-short"],
                "JWT_SECRET 长度不足",
            ),
            (
                vec!["proxy-scanner-rs", "--jwt-expires-in-secs", "0"],
                "JWT_EXPIRES_IN_SECS 必须大于 0",
            ),
            (
                vec!["proxy-scanner-rs", "--admin-username", "   "],
                "ADMIN_USERNAME 不能为空",
            ),
            (
                vec!["proxy-scanner-rs", "--admin-password", "12345"],
                "ADMIN_PASSWORD 长度不能少于 6 个字符",
            ),
            (
                vec!["proxy-scanner-rs", "--rate-limit-per-sec", "0"],
                "RATE_LIMIT_PER_SEC 必须在 1..=10000 之间",
            ),
            (
                vec!["proxy-scanner-rs", "--rate-limit-burst", "0"],
                "RATE_LIMIT_BURST 必须在 1..=100000 之间",
            ),
            (
                vec!["proxy-scanner-rs", "--rate-limit-cleanup-interval-secs", "0"],
                "RATE_LIMIT_CLEANUP_INTERVAL_SECS 必须在 1..=86400 之间",
            ),
            (
                vec!["proxy-scanner-rs", "--scan-poll-interval-secs", "0"],
                "SCAN_POLL_INTERVAL_SECS 必须大于 0",
            ),
            (
                vec!["proxy-scanner-rs", "--scan-max-concurrency", "0"],
                "SCAN_MAX_CONCURRENCY 必须大于 0",
            ),
            (
                vec!["proxy-scanner-rs", "--scan-tcp-timeout-ms", "50"],
                "SCAN_TCP_TIMEOUT_MS 必须在 100..=10000 毫秒范围内",
            ),
            (
                vec!["proxy-scanner-rs", "--scan-verify-timeout-ms", "60000"],
                "SCAN_VERIFY_TIMEOUT_MS 必须在 500..=30000 毫秒范围内",
            ),
            (
                vec!["proxy-scanner-rs", "--speed-test-interval-secs", "0"],
                "SPEED_TEST_INTERVAL_SECS 必须大于 0",
            ),
            (
                vec!["proxy-scanner-rs", "--speed-test-max-concurrency", "0"],
                "SPEED_TEST_MAX_CONCURRENCY 必须大于 0",
            ),
        ];

        for (args, expected_msg) in cases {
            let cli = Cli::try_parse_from(&args).expect("args should parse into raw struct");
            let err = Config::from_args(cli.config)
                .expect_err(&format!("args {args:?} should fail validation"));
            assert!(
                err.to_string().contains(expected_msg),
                "expected error containing '{expected_msg}', got '{err}'"
            );
        }
    }
}

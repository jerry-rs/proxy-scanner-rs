use std::future::Future;
use std::time::Duration;

use anyhow::Context;

use crate::config::BootstrapConfig;
use crate::db::retry_on_conflict;
use crate::features::schedules::BUILTIN_RUNNERS;
use crate::features::schedules::runner::repo as runner_repo;
use crate::features::schedules::task::repo as task_repo;
use crate::models::{ProxyApp, ProxyUrl, ScheduleTask, User};

struct DefaultProxyApp {
    name: &'static str,
    description: &'static str,
    ports: &'static [u16],
    enabled: bool,
}

const DEFAULT_PROXY_APPS: &[DefaultProxyApp] = &[
    DefaultProxyApp {
        name: "Clash",
        description: "Clash / Mihomo / ClashX / FlClash / Mihomo Party / Clash Nyanpasu / Stash 常见混合与 SOCKS5 端口",
        ports: &[7890, 7891],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Clash Verge Rev",
        description: "Clash Verge Rev 默认混合代理端口",
        ports: &[7897],
        enabled: true,
    },
    DefaultProxyApp {
        name: "OpenClash",
        description: "OpenWrt OpenClash 常见 HTTP / SOCKS5 / Mixed 代理端口",
        ports: &[7890, 7891, 7893],
        enabled: true,
    },
    DefaultProxyApp {
        name: "v2rayN",
        description: "v2rayN / v2rayNG 默认 SOCKS5 / HTTP 本地代理端口",
        ports: &[10808, 10809],
        enabled: true,
    },
    DefaultProxyApp {
        name: "v2rayA",
        description: "v2rayA 默认 SOCKS5 / HTTP 与分流代理端口",
        ports: &[20170, 20171, 20172],
        enabled: true,
    },
    DefaultProxyApp {
        name: "V2RayU",
        description: "macOS V2RayU 常见 SOCKS5 / HTTP 本地代理端口",
        ports: &[1080, 1086, 1087],
        enabled: true,
    },
    DefaultProxyApp {
        name: "V2RayXS",
        description: "macOS V2RayXS 默认 SOCKS5 / HTTP 代理端口",
        ports: &[1081, 8001],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Qv2ray",
        description: "Qv2ray 默认 SOCKS5 / HTTP 本地代理端口",
        ports: &[1089, 8889],
        enabled: true,
    },
    DefaultProxyApp {
        name: "sing-box",
        description: "sing-box / NekoRay / NekoBox / Throne 常见混合代理端口",
        ports: &[2080],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Hiddify",
        description: "Hiddify 默认本地混合代理端口",
        ports: &[12334],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Karing",
        description: "Karing 默认全局与规则分流代理端口",
        ports: &[3066, 3067],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Surge",
        description: "Surge / Quantumult X 默认 HTTP / SOCKS5 共享代理端口",
        ports: &[6152, 6153],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Shadowrocket",
        description: "Shadowrocket 局域网共享代理默认端口",
        ports: &[1082],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Loon",
        description: "Loon 局域网 Wi-Fi 共享常见 SOCKS5 / HTTP 代理端口",
        ports: &[7221, 7222],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Shadowsocks",
        description: "Shadowsocks / ShadowsocksR / Trojan / NaiveProxy 通用 SOCKS5 端口",
        ports: &[1080],
        enabled: true,
    },
    DefaultProxyApp {
        name: "ShadowsocksX-NG",
        description: "macOS ShadowsocksX-NG 常见 SOCKS5 / HTTP 本地代理端口",
        ports: &[1086, 1087],
        enabled: true,
    },
    DefaultProxyApp {
        name: "Privoxy",
        description: "Privoxy 默认 HTTP 代理端口（按需启用）",
        ports: &[8118],
        enabled: false,
    },
    DefaultProxyApp {
        name: "Squid",
        description: "Squid / 企业级常见 HTTP 代理端口（按需启用）",
        ports: &[3128],
        enabled: false,
    },
    DefaultProxyApp {
        name: "Tor",
        description: "Tor 守护进程与 Tor Browser 默认 SOCKS5 端口（按需启用）",
        ports: &[9050, 9150],
        enabled: false,
    },
    DefaultProxyApp {
        name: "HTTP Proxy",
        description: "GOST / TinyProxy / Charles / 通用 HTTP 代理端口（易与常规服务重叠，按需启用）",
        ports: &[8080, 8888],
        enabled: false,
    },
];

struct DefaultProxyUrl {
    name: &'static str,
    description: &'static str,
    url: &'static str,
    range_bytes: Option<&'static str>,
    timeout_secs: u32,
    enabled: bool,
}

/// 默认预置代理网址（大文件使用 HTTP Range 仅拉取前 2MB，避免无效流量消耗；其余常用源默认关闭按需启用）。
const DEFAULT_PROXY_URLS: &[DefaultProxyUrl] = &[
    DefaultProxyUrl {
        name: "cloudflare",
        description: "Cloudflare 官方 Anycast 带宽测速（2MB）",
        url: "https://speed.cloudflare.com/__down?bytes=2097152",
        range_bytes: None,
        timeout_secs: 10,
        enabled: true,
    },
    DefaultProxyUrl {
        name: "huggingface",
        description: "AI 模型大文件下载测速（前 2MB）",
        url: "https://huggingface.co/bert-base-uncased/resolve/main/model.safetensors",
        range_bytes: Some("0-2097151"),
        timeout_secs: 10,
        enabled: true,
    },
    DefaultProxyUrl {
        name: "youtube",
        description: "YouTube 流媒体访问连通性检测",
        url: "https://www.youtube.com/",
        range_bytes: None,
        timeout_secs: 10,
        enabled: true,
    },
    DefaultProxyUrl {
        name: "google",
        description: "Google 零流量 204 连通性与首包延迟检测",
        url: "https://www.google.com/generate_204",
        range_bytes: None,
        timeout_secs: 8,
        enabled: false,
    },
    DefaultProxyUrl {
        name: "github",
        description: "GitHub 访问连通性检测",
        url: "https://github.com/",
        range_bytes: None,
        timeout_secs: 10,
        enabled: false,
    },
    DefaultProxyUrl {
        name: "cachefly",
        description: "CacheFly 通用 CDN 下载测速（前 2MB）",
        url: "https://cachefly.cachefly.net/10mb.test",
        range_bytes: Some("0-2097151"),
        timeout_secs: 10,
        enabled: false,
    },
    DefaultProxyUrl {
        name: "hetzner",
        description: "Hetzner 欧洲节点大文件下载测速（前 2MB）",
        url: "https://fsn1-speed.hetzner.com/100MB.bin",
        range_bytes: Some("0-2097151"),
        timeout_secs: 10,
        enabled: false,
    },
    DefaultProxyUrl {
        name: "telegram",
        description: "Telegram 可达性检测",
        url: "https://telegram.org/",
        range_bytes: None,
        timeout_secs: 10,
        enabled: false,
    },
];

#[derive(Clone, Copy)]
enum TaskIntervalSource {
    ScanPoll,
    SpeedTest,
}

impl TaskIntervalSource {
    fn resolve_secs(self, scan_poll_interval: Duration, speed_test_interval: Duration) -> i64 {
        let (secs, fallback) = match self {
            Self::ScanPoll => (scan_poll_interval.as_secs(), 10_800),
            Self::SpeedTest => (speed_test_interval.as_secs(), 180),
        };
        i64::try_from(secs).unwrap_or(fallback).max(1)
    }
}

struct DefaultScheduledTask {
    runner_key: &'static str,
    name: &'static str,
    description: &'static str,
    interval: TaskIntervalSource,
    initial_delay_secs: i64,
}

const DEFAULT_SCHEDULED_TASKS: &[DefaultScheduledTask] = &[
    DefaultScheduledTask {
        runner_key: "proxy_cidr_scan",
        name: "代理网段扫描任务",
        description: "按冷却周期扫描启用的代理网段，发现可用代理节点",
        interval: TaskIntervalSource::ScanPoll,
        initial_delay_secs: 2,
    },
    DefaultScheduledTask {
        runner_key: "proxy_node_test",
        name: "代理节点测速任务",
        description: "按固定周期使用启用的代理网址对代理节点执行流式测速与可用性检测",
        interval: TaskIntervalSource::SpeedTest,
        initial_delay_secs: 5,
    },
];

/// 启动期 Bootstrap 种子数据初始化：
/// 1. 若 `users` 表为空，创建初始管理员账号；
/// 2. 若 `proxy_apps` 表为空，预置常见代理软件及其默认探测端口；
/// 3. 若 `proxy_urls` 表为空，预置默认测速 URL；
/// 4. 在 `schedule_runners` 表中同步内置运行函数元数据；
/// 5. 在 `schedule_tasks` 表中确保内置定时任务已注册并关联到对应运行函数。
pub async fn bootstrap<F, Fut>(
    db: &toasty::Db,
    config: BootstrapConfig,
    hash_password: F,
) -> anyhow::Result<()>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = anyhow::Result<String>>,
{
    let BootstrapConfig {
        admin_username,
        admin_password,
        scan_poll_interval,
        speed_test_interval,
    } = config;
    seed_admin_user(db, admin_username, admin_password, hash_password).await?;
    seed_proxy_apps(db).await?;
    seed_proxy_urls(db).await?;
    seed_schedule_runners(db).await?;
    seed_scheduled_tasks(db, scan_poll_interval, speed_test_interval).await?;
    Ok(())
}

async fn seed_admin_user<F, Fut>(
    db: &toasty::Db,
    admin_username: String,
    admin_password: String,
    hash_password: F,
) -> anyhow::Result<()>
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = anyhow::Result<String>>,
{
    let mut reader = db.clone();
    let existing_user = User::all()
        .first()
        .exec(&mut reader)
        .await
        .context("查询 users 表失败")?;

    if existing_user.is_some() {
        return Ok(());
    }

    let password_hash = hash_password(admin_password).await?;

    retry_on_conflict(|| {
        let mut db = db.clone();
        let username = admin_username.clone();
        let password_hash = password_hash.clone();
        async move {
            User::create()
                .username(username)
                .password_hash(password_hash)
                .exec(&mut db)
                .await
        }
    })
    .await
    .context("创建初始管理员账号失败")?;

    tracing::info!(username = %admin_username, "initialized default admin user");
    Ok(())
}

async fn seed_proxy_apps(db: &toasty::Db) -> anyhow::Result<()> {
    let mut reader = db.clone();
    let existing_app = ProxyApp::all()
        .first()
        .exec(&mut reader)
        .await
        .context("查询 proxy_apps 表失败")?;

    if existing_app.is_some() {
        return Ok(());
    }

    for app in DEFAULT_PROXY_APPS {
        retry_on_conflict(|| {
            let mut db = db.clone();
            let ports = app.ports.to_vec();
            async move {
                ProxyApp::create()
                    .name(app.name)
                    .description(app.description)
                    .ports(ports)
                    .enabled(app.enabled)
                    .exec(&mut db)
                    .await
            }
        })
        .await
        .with_context(|| format!("预置默认代理软件 '{}' 失败", app.name))?;
    }

    tracing::info!(
        count = DEFAULT_PROXY_APPS.len(),
        "initialized default proxy apps"
    );
    Ok(())
}

async fn seed_proxy_urls(db: &toasty::Db) -> anyhow::Result<()> {
    let mut reader = db.clone();
    let existing_url = ProxyUrl::all()
        .first()
        .exec(&mut reader)
        .await
        .context("查询 proxy_urls 表失败")?;

    if existing_url.is_some() {
        return Ok(());
    }

    for target in DEFAULT_PROXY_URLS {
        retry_on_conflict(|| {
            let mut db = db.clone();
            async move {
                let mut builder = ProxyUrl::create()
                    .name(target.name)
                    .description(target.description)
                    .url(target.url)
                    .timeout_secs(target.timeout_secs)
                    .enabled(target.enabled);
                if let Some(range) = target.range_bytes {
                    builder = builder.range_bytes(range);
                }
                builder.exec(&mut db).await
            }
        })
        .await
        .with_context(|| format!("预置默认测速 URL '{}' 失败", target.name))?;

        tracing::info!(target = target.name, "initialized default proxy url");
    }

    Ok(())
}

async fn seed_schedule_runners(db: &toasty::Db) -> anyhow::Result<()> {
    for spec in BUILTIN_RUNNERS {
        runner_repo::sync_runner(db, spec.runner_key, spec.name, spec.description)
            .await
            .with_context(|| format!("同步内置运行函数 '{}' 失败", spec.runner_key))?;
    }
    Ok(())
}

async fn seed_scheduled_tasks(
    db: &toasty::Db,
    scan_poll_interval: Duration,
    speed_test_interval: Duration,
) -> anyhow::Result<()> {
    let mut reader = db.clone();
    let existing = ScheduleTask::all()
        .first()
        .exec(&mut reader)
        .await
        .context("查询 schedule_tasks 表失败")?;

    if existing.is_none() {
        for task in DEFAULT_SCHEDULED_TASKS {
            let runner = runner_repo::find_runner_by_key(db, task.runner_key)
                .await
                .with_context(|| format!("查询运行函数 '{}' 失败", task.runner_key))?
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "初始化默认定时任务 '{}' 失败：未找到运行函数 '{}'",
                        task.name,
                        task.runner_key
                    )
                })?;

            let interval_secs = task
                .interval
                .resolve_secs(scan_poll_interval, speed_test_interval);
            task_repo::seed_default_task(
                db,
                runner.id,
                task.name,
                task.description,
                interval_secs,
                task.initial_delay_secs,
            )
            .await
            .with_context(|| format!("初始化默认定时任务 '{}' 失败", task.name))?;
        }

        tracing::info!(
            count = DEFAULT_SCHEDULED_TASKS.len(),
            "initialized default scheduled tasks"
        );
        return Ok(());
    }

    task_repo::recover_tasks_on_startup(db)
        .await
        .context("启动期恢复 schedule_tasks 状态失败")?;

    Ok(())
}

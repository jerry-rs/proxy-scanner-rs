pub mod dto;
pub mod handler;
pub mod repo;

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::routing::get;
use dashmap::DashMap;
use futures::{Stream, StreamExt};
use ipnetwork::IpNetwork;
use jiff::{SignedDuration, Timestamp};
use reqwest::header::RANGE;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

use crate::db::retry_on_conflict;
use crate::features::proxies::node::repo::{self as proxy_node_repo, ProxyNodeTestResult};
use crate::models::{ProxyApp, ProxyCidr, ProxyNode, ProxyProtocol, ProxyUrl};
use crate::state::{AppState, InFlightGuard};

// ---------------------------------------------------------------------------
// 路由与内置运行函数定义
// ---------------------------------------------------------------------------

/// 内置运行函数元数据定义（同时作为 `schedule_runners` 表启动期同步的单一来源）。
#[derive(Debug, Clone, Copy)]
pub struct BuiltinRunnerSpec {
    pub runner_key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

pub const BUILTIN_RUNNERS: &[BuiltinRunnerSpec] = &[
    BuiltinRunnerSpec {
        runner_key: "proxy_cidr_scan",
        name: "代理网段扫描",
        description: "按冷却周期扫描启用的代理网段，发现可用代理节点",
    },
    BuiltinRunnerSpec {
        runner_key: "proxy_node_test",
        name: "代理节点测速",
        description: "使用启用的代理网址对代理节点执行流式测速与可用性检测",
    },
    BuiltinRunnerSpec {
        runner_key: "proxy_node_prune",
        name: "代理节点清理",
        description: "清理连续超过 7 天不可用的失效代理节点",
    },
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scheduled-tasks/runners", get(handler::list))
        .route(
            "/scheduled-tasks/runners/{id}",
            get(handler::get_one)
                .patch(handler::update)
                .delete(handler::delete),
        )
}

/// 向运行函数注册表注册内置运行函数（运行期仍可通过 `RunnerRegistry::register` / `unregister` 动态增减）。
pub fn register_builtin_runners(registry: &RunnerRegistry) {
    registry.register("proxy_cidr_scan", |state, manual| async move {
        run_enabled_cidrs(&state, !manual)
            .await
            .map_err(|err| err.to_string())
    });

    registry.register("proxy_node_test", |state, _manual| async move {
        run_speed_test_cycle(&state)
            .await
            .map_err(|err| err.to_string())
    });

    registry.register("proxy_node_prune", |state, _manual| async move {
        proxy_node_repo::prune_unavailable_nodes(&state.db, 7 * 86_400)
            .await
            .map(|_| ())
            .map_err(|err| err.to_string())
    });
}

// ---------------------------------------------------------------------------
// 运行时注册表（RunnerRegistry）
// ---------------------------------------------------------------------------

/// 运行函数返回的异步结果。
pub type RunnerFuture = Pin<Box<dyn Future<Output = Result<(), String>> + Send>>;

/// 动态注册的运行函数签名：参数为 `(state, manual)`。
pub type RunnerFn = Arc<dyn Fn(AppState, bool) -> RunnerFuture + Send + Sync>;

/// 运行时定时任务运行函数注册表（无锁并发安全）：
/// - 负责维护 `runner_key -> Rust 异步执行体` 映射；
/// - 运行函数的名称、说明与启停状态持久化在 `schedule_runners` 表中；
/// - 支持运行时通过 [`register`](Self::register) / [`unregister`](Self::unregister) 动态增减。
#[derive(Clone, Default)]
pub struct RunnerRegistry {
    runners: Arc<DashMap<String, RunnerFn>>,
}

impl fmt::Debug for RunnerRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunnerRegistry")
            .field("registered_keys", &self.list_keys())
            .finish()
    }
}

impl RunnerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 动态注册或覆盖一个定时任务运行函数。
    pub fn register<F, Fut>(&self, key: impl Into<String>, runner: F)
    where
        F: Fn(AppState, bool) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        let key = key.into().trim().to_ascii_lowercase();
        let runner_fn: RunnerFn =
            Arc::new(move |state, manual| Box::pin(runner(state, manual)));
        self.runners.insert(key, runner_fn);
    }

    /// 动态移除指定运行函数；返回是否确实存在并移除了该运行函数。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn unregister(&self, key: &str) -> bool {
        self.runners.remove(key).is_some()
    }

    /// 判断指定 `runner_key` 是否已在运行时注册。
    pub fn contains(&self, key: &str) -> bool {
        self.runners.contains_key(key)
    }

    /// 获取已注册的运行函数执行体。
    pub fn get(&self, key: &str) -> Option<RunnerFn> {
        self.runners.get(key).map(|entry| Arc::clone(entry.value()))
    }

    /// 列出所有已注册运行函数的 `runner_key`（按字母升序排列）。
    pub fn list_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .runners
            .iter()
            .map(|entry| entry.key().clone())
            .collect();
        keys.sort();
        keys
    }
}

// ---------------------------------------------------------------------------
// 内置运行函数实现：代理网段扫描（proxy_cidr_scan）
// ---------------------------------------------------------------------------

/// 代理协议验证使用的轻量级探测主机。
const VERIFY_TARGET_HOST: &str = "cp.cloudflare.com";
const VERIFY_TARGET_PORT: u16 = 443;

/// HTTP CONNECT 探测报文（编译期常量，零堆分配）。
const HTTP_CONNECT_REQ: &[u8] = b"CONNECT cp.cloudflare.com:443 HTTP/1.1\r\n\
Host: cp.cloudflare.com:443\r\n\
Proxy-Connection: close\r\n\r\n";

/// SOCKS5 域名 CONNECT 探测报文（VER=5, CMD=1, RSV=0, ATYP=3, LEN, HOST, PORT；编译期构造，零堆分配）。
const SOCKS5_CONNECT_REQ_LEN: usize = 5 + VERIFY_TARGET_HOST.len() + 2;
const SOCKS5_CONNECT_REQ: [u8; SOCKS5_CONNECT_REQ_LEN] = {
    let host = VERIFY_TARGET_HOST.as_bytes();
    assert!(host.len() <= u8::MAX as usize);
    let port = VERIFY_TARGET_PORT.to_be_bytes();
    let mut buf = [0u8; SOCKS5_CONNECT_REQ_LEN];
    buf[0] = 0x05;
    buf[1] = 0x01;
    buf[2] = 0x00;
    buf[3] = 0x03;
    buf[4] = host.len() as u8;
    let mut i = 0;
    while i < host.len() {
        buf[5 + i] = host[i];
        i += 1;
    }
    buf[5 + host.len()] = port[0];
    buf[6 + host.len()] = port[1];
    buf
};

/// 并发扫描启用的代理网段并等待本轮结束（供定时任务 `proxy_cidr_scan` 调用）：
/// - `respect_cooldown = true`：仅扫描已过 `rescan_delay_secs` 冷却周期的网段（周期调度）；
/// - `respect_cooldown = false`：忽略冷却周期，立即扫描所有启用网段（手动触发）。
async fn run_enabled_cidrs(state: &AppState, respect_cooldown: bool) -> toasty::Result<()> {
    let mut db = state.db.clone();
    let cidrs = ProxyCidr::all()
        .filter(ProxyCidr::fields().enabled().eq(true))
        .exec(&mut db)
        .await?;

    let now = Timestamp::now();
    let mut handles = Vec::new();

    for cidr in cidrs {
        if state.shutdown.is_cancelled() {
            break;
        }

        if respect_cooldown {
            let is_due = match cidr.last_completed_at {
                None => true,
                Some(last_completed) => {
                    let due_at = last_completed
                        .checked_add(SignedDuration::from_secs(cidr.rescan_delay_secs))
                        .unwrap_or(Timestamp::MAX);
                    now >= due_at
                }
            };

            if !is_due {
                continue;
            }
        }

        let Some(guard) = state.running_cidr.try_acquire(cidr.id) else {
            tracing::debug!(cidr_id = cidr.id, cidr = %cidr.cidr, "cidr already scanning, skipping");
            continue;
        };

        let task_state = state.clone();
        handles.push(tokio::spawn(async move {
            scan_cidr_with_guard(task_state, cidr, guard).await;
        }));
    }

    for handle in handles {
        if let Err(err) = handle.await {
            tracing::warn!(error = ?err, "CIDR scan task join error");
        }
    }

    Ok(())
}

/// 单个网段的完整流式并发扫描流程。
/// 持有 `InFlightGuard`，任务结束/取消时自动释放防重入锁。
async fn scan_cidr_with_guard(state: AppState, cidr: ProxyCidr, _guard: InFlightGuard) {
    let cidr_id = cidr.id;

    let network = match IpNetwork::from_str(&cidr.cidr) {
        Ok(net) => net,
        Err(err) => {
            tracing::error!(cidr_id, cidr = %cidr.cidr, error = %err, "invalid CIDR in database");
            return;
        }
    };

    let ports = match collect_enabled_ports(&state.db).await {
        Ok(ports) => ports,
        Err(err) => {
            tracing::error!(
                cidr_id,
                cidr = %cidr.cidr,
                error = %err,
                "failed to load enabled proxy app ports for CIDR scan"
            );
            return;
        }
    };

    if ports.is_empty() {
        tracing::warn!(
            cidr_id,
            cidr = %cidr.cidr,
            "no enabled proxy apps with ports configured, skipping CIDR scan"
        );
        return;
    }

    let started = Instant::now();
    let discovered_count = &AtomicU64::new(0);
    let open_ports_count = &AtomicU64::new(0);

    tracing::info!(
        cidr_id,
        cidr = %cidr.cidr,
        ports = ?ports,
        max_concurrency = state.config.schedule.scan_max_concurrency,
        "starting streaming CIDR scan"
    );

    // 惰性迭代器生成 (IpAddr, port_idx)，严禁 collect() 到 Vec，内存占用恒定 O(max_concurrency)
    let port_count = ports.len();
    let target_iter =
        iter_host_ips(network).flat_map(move |ip| (0..port_count).map(move |idx| (ip, idx)));

    let max_concurrency = state.config.schedule.scan_max_concurrency;
    let tcp_timeout = state.config.schedule.scan_tcp_timeout;
    let verify_timeout = state.config.schedule.scan_verify_timeout;
    let ports = ports.as_slice();
    let shutdown = &state.shutdown;
    let db = &state.db;

    futures::stream::iter(target_iter)
        .take_while(|_| std::future::ready(!shutdown.is_cancelled()))
        .for_each_concurrent(max_concurrency, |(ip, port_idx)| async move {
            let addr = SocketAddr::new(ip, ports[port_idx]);
            let Some(stream) = connect_with_cancel(addr, tcp_timeout, shutdown).await else {
                return;
            };

            open_ports_count.fetch_add(1, Ordering::Relaxed);

            if let Some(protocol) =
                verify_clash_proxy(addr, stream, tcp_timeout, verify_timeout, shutdown).await
            {
                let ip_str = ip.to_string();
                let proxy_url = format!("{}://{addr}", protocol.as_str());
                match proxy_node_repo::upsert_discovered(db, &ip_str, &proxy_url, protocol).await {
                    Ok(_) => {
                        discovered_count.fetch_add(1, Ordering::Relaxed);
                        tracing::info!(
                            cidr_id,
                            proxy_url = %proxy_url,
                            protocol = protocol.as_str(),
                            "discovered verified proxy node"
                        );
                    }
                    Err(err) => {
                        tracing::warn!(
                            cidr_id,
                            proxy_url = %proxy_url,
                            error = %err,
                            "failed to upsert discovered proxy node"
                        );
                    }
                }
            }
        })
        .await;

    if shutdown.is_cancelled() {
        tracing::info!(
            cidr_id,
            cidr = %cidr.cidr,
            elapsed_ms = started.elapsed().as_millis(),
            "CIDR scan interrupted by shutdown signal; last_completed_at not updated"
        );
        return;
    }

    // 仅在全部 IP 与端口扫描结束后，更新 last_completed_at（Fixed Delay 冷却计时起点）
    let completed_at = Timestamp::now();
    let update_res = retry_on_conflict(|| {
        let mut db = state.db.clone();
        async move {
            ProxyCidr::update_by_id(cidr_id)
                .last_completed_at(completed_at)
                .exec(&mut db)
                .await
        }
    })
    .await;

    match update_res {
        Ok(()) => {
            tracing::info!(
                cidr_id,
                cidr = %cidr.cidr,
                open_ports = open_ports_count.load(Ordering::Relaxed),
                discovered_proxies = discovered_count.load(Ordering::Relaxed),
                elapsed_ms = started.elapsed().as_millis(),
                "CIDR scan completed"
            );
        }
        Err(err) => {
            tracing::warn!(
                cidr_id,
                cidr = %cidr.cidr,
                error = %err,
                "CIDR scan finished but failed to update last_completed_at (cidr may have been deleted)"
            );
        }
    }
}

/// 汇总所有已启用代理软件的监听端口（去重并升序排列）。
async fn collect_enabled_ports(db: &toasty::Db) -> toasty::Result<Vec<u16>> {
    let mut reader = db.clone();
    let apps = ProxyApp::all()
        .filter(ProxyApp::fields().enabled().eq(true))
        .exec(&mut reader)
        .await?;

    let mut ports = BTreeSet::new();
    for app in apps {
        for port in app.ports {
            if port > 0 {
                ports.insert(port);
            }
        }
    }
    Ok(ports.into_iter().collect())
}

/// 惰性遍历网段中的主机 IP（IPv4 前缀 < 31 时跳过网络地址与广播地址）。
fn iter_host_ips(network: IpNetwork) -> impl Iterator<Item = IpAddr> {
    let skip_v4 = match network {
        IpNetwork::V4(v4) if v4.prefix() < 31 => {
            Some((IpAddr::V4(v4.network()), IpAddr::V4(v4.broadcast())))
        }
        _ => None,
    };
    network
        .iter()
        .filter(move |ip| skip_v4.is_none_or(|(net, bcast)| *ip != net && *ip != bcast))
}

/// 在超时与停机取消约束下执行异步操作（`biased` 优先响应停机信号）。
async fn with_timeout_and_cancel<T>(
    timeout: Duration,
    shutdown: &CancellationToken,
    fut: impl Future<Output = Option<T>>,
) -> Option<T> {
    tokio::select! {
        biased;
        () = shutdown.cancelled() => None,
        res = tokio::time::timeout(timeout, fut) => res.ok().flatten(),
    }
}

/// 带超时与停机取消感知的快速 TCP 探测。
async fn connect_with_cancel(
    addr: SocketAddr,
    timeout: Duration,
    shutdown: &CancellationToken,
) -> Option<TcpStream> {
    with_timeout_and_cancel(timeout, shutdown, async {
        TcpStream::connect(addr).await.ok()
    })
    .await
}

/// 轻量级代理握手验证：
/// 1. 在已建立的 TCP 连接上探测 HTTP CONNECT 代理握手（覆盖 mixed-port 与 HTTP 端口）；
/// 2. 若非 HTTP 代理，则探测 SOCKS5 无认证握手与 CONNECT 隧道验证（覆盖 SOCKS5 端口）。
async fn verify_clash_proxy(
    addr: SocketAddr,
    mut stream: TcpStream,
    tcp_timeout: Duration,
    verify_timeout: Duration,
    shutdown: &CancellationToken,
) -> Option<ProxyProtocol> {
    let _ = stream.set_nodelay(true);

    if probe_http_connect(&mut stream, verify_timeout, shutdown).await {
        return Some(ProxyProtocol::Http);
    }

    drop(stream);

    let mut socks_stream = connect_with_cancel(addr, tcp_timeout, shutdown).await?;
    let _ = socks_stream.set_nodelay(true);

    probe_socks5_handshake(&mut socks_stream, verify_timeout, shutdown)
        .await
        .then_some(ProxyProtocol::Socks5)
}

/// HTTP CONNECT 轻量级握手：发送 CONNECT 请求并验证状态行是否为 `HTTP/1.x 200`。
async fn probe_http_connect<S>(
    stream: &mut S,
    timeout: Duration,
    shutdown: &CancellationToken,
) -> bool
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    with_timeout_and_cancel(timeout, shutdown, async {
        stream.write_all(HTTP_CONNECT_REQ).await.ok()?;
        let mut buf = [0u8; 64];
        let n = stream.read(&mut buf).await.ok()?;
        let status_line = std::str::from_utf8(&buf[..n]).ok()?.lines().next()?;
        status_line
            .strip_prefix("HTTP/1.1 200")
            .or_else(|| status_line.strip_prefix("HTTP/1.0 200"))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
            .then_some(())
    })
    .await
    .is_some()
}

/// SOCKS5 轻量级握手：完成 No-Auth 协商（0x05 0x00）并发起域名 CONNECT 验证隧道建立成功。
async fn probe_socks5_handshake<S>(
    stream: &mut S,
    timeout: Duration,
    shutdown: &CancellationToken,
) -> bool
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    with_timeout_and_cancel(timeout, shutdown, async {
        // 1. SOCKS5 握手：VER=5, NMETHODS=1, METHOD=0x00 (No Auth)
        stream.write_all(&[0x05, 0x01, 0x00]).await.ok()?;
        let mut greeting_reply = [0u8; 2];
        stream.read_exact(&mut greeting_reply).await.ok()?;
        if greeting_reply != [0x05, 0x00] {
            return None;
        }

        // 2. SOCKS5 CONNECT：VER=5, CMD=1 (CONNECT), RSV=0, ATYP=3 (DOMAIN)
        stream.write_all(&SOCKS5_CONNECT_REQ).await.ok()?;

        let mut reply_head = [0u8; 4];
        stream.read_exact(&mut reply_head).await.ok()?;
        // VER=5, REP=0x00 (succeeded)
        (reply_head[0] == 0x05 && reply_head[1] == 0x00).then_some(())
    })
    .await
    .is_some()
}

// ---------------------------------------------------------------------------
// 内置运行函数实现：代理节点测速（proxy_node_test）
// ---------------------------------------------------------------------------

/// 单次测速结果。
struct TestOutcome {
    is_available: bool,
    speed_kbps: f64,
    latency_ms: Option<u32>,
}

/// 待测速的唯一代理端点（将同一 `proxy_url` 下的多条按网址拆分行聚合为一次连接测速）。
#[derive(Debug, Clone)]
struct SpeedTestEndpoint {
    ip: String,
    proxy_url: String,
    protocol: ProxyProtocol,
    oldest_checked_at: Option<Timestamp>,
    min_id: i64,
}

/// 执行单轮流式测速并按每个启用的 `ProxyUrl` 独立持久化结果（供定时任务 `proxy_node_test` 周期或手动调度调用）。
async fn run_speed_test_cycle(state: &AppState) -> toasty::Result<()> {
    let mut db = state.db.clone();

    let targets = ProxyUrl::all()
        .filter(ProxyUrl::fields().enabled().eq(true))
        .order_by(ProxyUrl::fields().id().asc())
        .exec(&mut db)
        .await?;

    if targets.is_empty() {
        tracing::debug!("no enabled proxy urls configured, skipping speed test cycle");
        return Ok(());
    }

    let nodes = ProxyNode::all().exec(&mut db).await?;
    if nodes.is_empty() {
        return Ok(());
    }

    // 按 proxy_url 去重聚合，避免同一代理因多条网址记录被重复测速
    let mut grouped: HashMap<String, SpeedTestEndpoint> = HashMap::new();
    for node in nodes {
        grouped
            .entry(node.proxy_url.clone())
            .and_modify(|entry| {
                entry.min_id = entry.min_id.min(node.id);
                entry.oldest_checked_at = match (entry.oldest_checked_at, node.last_checked_at) {
                    (None, _) | (_, None) => None,
                    (Some(a), Some(b)) => Some(a.min(b)),
                };
            })
            .or_insert_with(|| SpeedTestEndpoint {
                ip: node.ip,
                proxy_url: node.proxy_url,
                protocol: node.protocol,
                oldest_checked_at: node.last_checked_at,
                min_id: node.id,
            });
    }

    let mut endpoints: Vec<SpeedTestEndpoint> = grouped.into_values().collect();

    // 优先测速最久未测的代理端点（`oldest_checked_at == None` 排最前，其次按时间升序）
    endpoints.sort_by(|a, b| match (a.oldest_checked_at, b.oldest_checked_at) {
        (None, None) => a.min_id.cmp(&b.min_id),
        (None, Some(_)) => std::cmp::Ordering::Less,
        (Some(_), None) => std::cmp::Ordering::Greater,
        (Some(ta), Some(tb)) => ta.cmp(&tb).then_with(|| a.min_id.cmp(&b.min_id)),
    });

    let max_concurrency = state.config.schedule.speed_test_max_concurrency;
    let started = Instant::now();
    let targets = targets.as_slice();
    let shutdown = &state.shutdown;
    let schedule = &state.config.schedule;
    let db = &state.db;

    tracing::info!(
        endpoint_count = endpoints.len(),
        target_count = targets.len(),
        max_concurrency,
        "starting speed test cycle"
    );

    futures::stream::iter(endpoints)
        .take_while(|_| std::future::ready(!shutdown.is_cancelled()))
        .for_each_concurrent(max_concurrency, |endpoint| async move {
            // 通过全局信号量严格控制跨任务并发测速连接数
            let _permit = tokio::select! {
                biased;
                () = shutdown.cancelled() => return,
                res = schedule.acquire_speed_test_permit() => match res {
                    Some(permit) => permit,
                    None => return,
                },
            };

            evaluate_endpoint_against_targets(db, &endpoint, targets, shutdown).await;
        })
        .await;

    tracing::info!(
        elapsed_ms = started.elapsed().as_millis(),
        "speed test cycle finished"
    );

    Ok(())
}

/// 逐个代理网址评估单个代理端点（复用同一个 `reqwest::Client` 避免重复初始化 TLS/证书库），
/// 并在所有启用网址测完后按 `(proxy_url, url_id)` 分别写回 `proxy_nodes`。
async fn evaluate_endpoint_against_targets(
    db: &toasty::Db,
    endpoint: &SpeedTestEndpoint,
    targets: &[ProxyUrl],
    shutdown: &CancellationToken,
) {
    let mut results = Vec::with_capacity(targets.len());

    if let Some(client) = build_node_client(&endpoint.proxy_url) {
        for target in targets {
            if shutdown.is_cancelled() {
                return;
            }

            let Some(outcome) =
                test_single_target(&client, &endpoint.proxy_url, target, shutdown).await
            else {
                // 停机取消时中断当前节点评估，不写入半截失败状态
                return;
            };

            results.push(ProxyNodeTestResult {
                url_id: target.id,
                is_available: outcome.is_available,
                speed_kbps: outcome.speed_kbps,
                latency_ms: outcome.latency_ms,
                checked_at: Timestamp::now(),
            });
        }
    } else {
        let now = Timestamp::now();
        for target in targets {
            results.push(ProxyNodeTestResult {
                url_id: target.id,
                is_available: false,
                speed_kbps: 0.0,
                latency_ms: None,
                checked_at: now,
            });
        }
    }

    if shutdown.is_cancelled() {
        return;
    }

    if let Err(err) = proxy_node_repo::save_test_results(
        db,
        &endpoint.ip,
        &endpoint.proxy_url,
        endpoint.protocol,
        &results,
    )
    .await
    {
        tracing::warn!(
            proxy_url = %endpoint.proxy_url,
            error = %err,
            "failed to save proxy node test results"
        );
    }
}

/// 为单个代理节点构建可跨目标复用的 `reqwest::Client`（`pool_max_idle_per_host(0)` 防止残留空闲代理连接）。
fn build_node_client(proxy_url: &str) -> Option<reqwest::Client> {
    let proxy = match reqwest::Proxy::all(proxy_url) {
        Ok(proxy) => proxy,
        Err(err) => {
            tracing::warn!(proxy_url, error = %err, "invalid proxy URL for speed test");
            return None;
        }
    };

    match reqwest::Client::builder()
        .proxy(proxy)
        .pool_max_idle_per_host(0)
        .connect_timeout(Duration::from_secs(6))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
    {
        Ok(client) => Some(client),
        Err(err) => {
            tracing::warn!(proxy_url, error = %err, "failed to build speed test reqwest client");
            None
        }
    }
}

fn build_target_request(client: &reqwest::Client, target: &ProxyUrl) -> reqwest::RequestBuilder {
    let timeout = Duration::from_secs(u64::from(target.timeout_secs));
    let mut req = client.get(&target.url).timeout(timeout);
    if let Some(range) = target.range_bytes.as_deref()
        && !range.is_empty()
    {
        req = req.header(RANGE, format!("bytes={range}"));
    }
    req
}

/// 流式零拷贝单目标测速：
/// - 复用节点级 `reqwest::Client`，按目标独立设置请求超时；
/// - 仅累加 `chunk.len()` 后立即释放分片，严禁整块缓冲响应体；
/// - 返回 `None` 表示因服务优雅停机而中断。
async fn test_single_target(
    client: &reqwest::Client,
    proxy_url: &str,
    target: &ProxyUrl,
    shutdown: &CancellationToken,
) -> Option<TestOutcome> {
    let req = build_target_request(client, target);

    let started = Instant::now();
    let response = tokio::select! {
        () = shutdown.cancelled() => return None,
        res = req.send() => match res {
            Ok(resp) => resp,
            Err(err) => {
                tracing::debug!(
                    proxy_url,
                    target = %target.name,
                    error = %err,
                    "speed test request failed"
                );
                return Some(failed_outcome());
            }
        },
    };

    if !response.status().is_success() {
        tracing::debug!(
            proxy_url,
            target = %target.name,
            status = %response.status(),
            "speed test returned non-2xx status"
        );
        return Some(failed_outcome());
    }

    let header_ttfb_ms = elapsed_millis_u32(started);
    measure_response_stream(
        response.bytes_stream(),
        proxy_url,
        &target.name,
        started,
        header_ttfb_ms,
        shutdown,
    )
    .await
}

/// 消费响应分片流并按零拷贝方式计算总下载速率与首包延迟（TTFB）。
async fn measure_response_stream<S, B, E>(
    stream: S,
    proxy_url: &str,
    target_name: &str,
    started: Instant,
    header_ttfb_ms: u32,
    shutdown: &CancellationToken,
) -> Option<TestOutcome>
where
    S: Stream<Item = Result<B, E>>,
    B: AsRef<[u8]>,
    E: std::fmt::Display,
{
    tokio::pin!(stream);
    let mut first_byte_ms: Option<u32> = None;
    let mut total_bytes: u64 = 0;

    loop {
        let next_chunk = tokio::select! {
            () = shutdown.cancelled() => return None,
            item = stream.next() => item,
        };

        match next_chunk {
            Some(Ok(chunk)) => {
                let len = chunk.as_ref().len();
                if first_byte_ms.is_none() && len > 0 {
                    first_byte_ms = Some(elapsed_millis_u32(started));
                }
                total_bytes = total_bytes.saturating_add(len as u64);
                // 显式丢弃 chunk，确保零缓冲、恒定内存占用
                drop(chunk);
            }
            Some(Err(err)) => {
                tracing::debug!(
                    proxy_url,
                    target = target_name,
                    error = %err,
                    "speed test response stream failed"
                );
                return Some(failed_outcome());
            }
            None => break,
        }
    }

    let total_secs = started.elapsed().as_secs_f64().max(0.001);
    let raw_kbps = (total_bytes as f64 / 1024.0) / total_secs;
    let speed_kbps = (raw_kbps * 100.0).round() / 100.0;
    let latency_ms = Some(first_byte_ms.unwrap_or(header_ttfb_ms));

    Some(TestOutcome {
        is_available: true,
        speed_kbps,
        latency_ms,
    })
}

fn failed_outcome() -> TestOutcome {
    TestOutcome {
        is_available: false,
        speed_kbps: 0.0,
        latency_ms: None,
    }
}

fn elapsed_millis_u32(started: Instant) -> u32 {
    u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    use super::*;
    use crate::db;

    #[tokio::test]
    async fn probe_http_connect_distinguishes_200_and_non_200() -> anyhow::Result<()> {
        let shutdown = CancellationToken::new();

        // 1. 返回 HTTP/1.1 200 Connection Established -> 判定为合法 HTTP 代理
        let (mut client_ok, mut server_ok) = duplex(1024);
        let ok_task = tokio::spawn(async move {
            let mut buf = [0u8; 256];
            let n = server_ok.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("CONNECT cp.cloudflare.com:443 HTTP/1.1"));
            let _ = server_ok
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .await;
        });
        assert!(probe_http_connect(&mut client_ok, Duration::from_secs(2), &shutdown).await);
        ok_task.await?;

        // 2. 返回 HTTP/1.1 403 Forbidden -> 拒绝
        let (mut client_err, mut server_err) = duplex(1024);
        let err_task = tokio::spawn(async move {
            let mut buf = [0u8; 256];
            let _ = server_err.read(&mut buf).await;
            let _ = server_err.write_all(b"HTTP/1.1 403 Forbidden\r\n\r\n").await;
        });
        assert!(!probe_http_connect(&mut client_err, Duration::from_secs(2), &shutdown).await);
        err_task.await?;

        Ok(())
    }

    #[tokio::test]
    async fn probe_socks5_handshake_distinguishes_success_and_auth_rejection() -> anyhow::Result<()>
    {
        let shutdown = CancellationToken::new();

        // 1. 接受 No-Auth 并返回 CONNECT 成功 (VER=5, REP=0)
        let (mut client_ok, mut server_ok) = duplex(1024);
        let ok_task = tokio::spawn(async move {
            let mut greet = [0u8; 3];
            assert!(server_ok.read_exact(&mut greet).await.is_ok());
            assert_eq!(greet, [0x05, 0x01, 0x00]);
            let _ = server_ok.write_all(&[0x05, 0x00]).await;

            let mut req_head = [0u8; 5];
            assert!(server_ok.read_exact(&mut req_head).await.is_ok());
            assert_eq!(&req_head[..4], &[0x05, 0x01, 0x00, 0x03]);
            let domain_len = usize::from(req_head[4]);
            let mut rest = vec![0u8; domain_len + 2];
            assert!(server_ok.read_exact(&mut rest).await.is_ok());
            assert_eq!(&rest[..domain_len], VERIFY_TARGET_HOST.as_bytes());
            assert_eq!(&rest[domain_len..], &VERIFY_TARGET_PORT.to_be_bytes());

            let _ = server_ok
                .write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                .await;
        });
        assert!(probe_socks5_handshake(&mut client_ok, Duration::from_secs(2), &shutdown).await);
        ok_task.await?;

        // 2. 拒绝无认证握手 (0x05, 0xFF)
        let (mut client_err, mut server_err) = duplex(1024);
        let err_task = tokio::spawn(async move {
            let mut greet = [0u8; 3];
            let _ = server_err.read_exact(&mut greet).await;
            let _ = server_err.write_all(&[0x05, 0xFF]).await;
        });
        assert!(
            !probe_socks5_handshake(&mut client_err, Duration::from_secs(2), &shutdown).await
        );
        err_task.await?;

        Ok(())
    }

    #[tokio::test]
    async fn build_target_request_sets_range_and_timeout_and_stream_measures_speed()
    -> anyhow::Result<()> {
        let mut db = db::init_db("turso::memory:").await?;
        let ranged_target = ProxyUrl::create()
            .name("ranged")
            .description("分段测速测试目标")
            .url("https://example.com/model.bin")
            .range_bytes("0-2097151")
            .timeout_secs(12)
            .enabled(true)
            .exec(&mut db)
            .await?;

        let client = reqwest::Client::builder().no_proxy().build()?;
        let req = build_target_request(&client, &ranged_target).build()?;
        assert_eq!(req.url().as_str(), "https://example.com/model.bin");
        assert_eq!(req.timeout(), Some(&Duration::from_secs(12)));
        assert_eq!(
            req.headers().get(RANGE).and_then(|v| v.to_str().ok()),
            Some("bytes=0-2097151")
        );

        let shutdown = CancellationToken::new();
        let started = Instant::now();
        let chunks: Vec<Result<Vec<u8>, &'static str>> = vec![
            Ok(Vec::new()),
            Ok(vec![b'a'; 32_768]),
            Ok(vec![b'b'; 32_768]),
        ];
        let ok_outcome = measure_response_stream(
            futures::stream::iter(chunks),
            "http://127.0.0.1:7890",
            "ranged",
            started,
            5,
            &shutdown,
        )
        .await
        .ok_or_else(|| anyhow::anyhow!("expected Some outcome"))?;
        assert!(ok_outcome.is_available);
        assert!(ok_outcome.speed_kbps > 0.0);
        assert!(ok_outcome.latency_ms.is_some());

        // 流中断出错 -> 返回失败结果
        let err_chunks: Vec<Result<Vec<u8>, &'static str>> =
            vec![Ok(vec![b'a'; 1024]), Err("simulated tcp reset")];
        let err_outcome = measure_response_stream(
            futures::stream::iter(err_chunks),
            "http://127.0.0.1:7890",
            "ranged",
            Instant::now(),
            5,
            &shutdown,
        )
        .await
        .ok_or_else(|| anyhow::anyhow!("expected Some failed outcome"))?;
        assert!(!err_outcome.is_available);
        assert_eq!(err_outcome.speed_kbps, 0.0);
        assert!(err_outcome.latency_ms.is_none());

        // 停机取消 -> 返回 None 避免写入半截失败状态
        shutdown.cancel();
        let cancelled = measure_response_stream(
            futures::stream::pending::<Result<Vec<u8>, &'static str>>(),
            "http://127.0.0.1:7890",
            "ranged",
            Instant::now(),
            5,
            &shutdown,
        )
        .await;
        assert!(cancelled.is_none());

        Ok(())
    }
}

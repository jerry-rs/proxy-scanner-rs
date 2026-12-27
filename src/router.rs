use std::borrow::Cow;

use axum::Router;
use axum::http::{HeaderMap, Request};
use tokio::time::{Instant, MissedTickBehavior, interval_at};
use tower_governor::GovernorLayer;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::{KeyExtractor, SmartIpKeyExtractor};
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;
use tracing::Span;

use crate::features::{auth, index, proxies, schedules};
use crate::state::AppState;

/// 允许透传的 `x-request-id` 请求头最大长度（防止恶意超长头撑爆日志）。
const MAX_REQUEST_ID_LEN: usize = 64;

/// 组装完整 Axum 应用：
/// - `/api/v1/*` 业务切片路由
/// - `index::router()` 提供 SPA 静态资源回退（`/api/*` 未命中保持 JSON 404）
/// - `CompressionLayer` (Brotli / Gzip) + `GovernorLayer`（客户端 IP 维度 GCRA 全局限流）+ `TraceLayer`
pub fn build_app(state: AppState) -> Router {
    let governor_conf = GovernorConfigBuilder::default()
        .key_extractor(SmartIpKeyExtractor)
        .period(state.config.governor.period)
        .burst_size(state.config.governor.burst_size)
        .use_headers()
        .finish()
        .expect("validated governor configuration must build GovernorConfig");

    let governor_limiter = governor_conf.limiter().clone();
    let cleanup_interval = state.config.governor.cleanup_interval;
    let shutdown = state.shutdown.clone();
    tokio::spawn(async move {
        let mut interval = interval_at(Instant::now() + cleanup_interval, cleanup_interval);
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                () = shutdown.cancelled() => break,
                _ = interval.tick() => {
                    governor_limiter.retain_recent();
                    governor_limiter.shrink_to_fit();
                    tracing::debug!(
                        storage_size = governor_limiter.len(),
                        "cleaned up expired rate limiter entries"
                    );
                }
            }
        }
    });

    let api_v1 = Router::new()
        .merge(index::api_router())
        .merge(auth::router())
        .merge(proxies::router())
        .merge(schedules::router());

    Router::new()
        .nest("/api/v1", api_v1)
        .merge(index::router())
        .layer(CompressionLayer::new().br(true).gzip(true))
        .layer(GovernorLayer::new(governor_conf))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|req: &Request<_>| make_http_span(req))
        )
        .with_state(state)
}

/// 为每个 HTTP 请求创建结构化 `tracing::Span`：
/// - 透传或生成 `request_id`（过滤非法字符，防止日志注入）
/// - 仅记录 `path` 而不记录 query string，避免潜在敏感参数泄漏
/// - 使用与限流层一致的 `SmartIpKeyExtractor` 提取 `client_ip`
/// - 健康检查 `/api/v1/health` 降级为 `DEBUG`，避免探活刷屏
fn make_http_span<B>(req: &Request<B>) -> Span {
    let request_id = extract_or_generate_request_id(req.headers());
    let method = req.method();
    let path = req.uri().path();
    let client_ip = SmartIpKeyExtractor.extract(req).ok();

    if path == "/api/v1/health" {
        tracing::debug_span!(
            "http_request",
            %request_id,
            %method,
            %path,
            client_ip = client_ip.map(tracing::field::display),
        )
    } else {
        tracing::info_span!(
            "http_request",
            %request_id,
            %method,
            %path,
            client_ip = client_ip.map(tracing::field::display),
        )
    }
}



fn extract_or_generate_request_id(headers: &HeaderMap) -> Cow<'_, str> {
    if let Some(value) = headers.get("x-request-id").and_then(|v| v.to_str().ok())
        && !value.is_empty()
        && value.len() <= MAX_REQUEST_ID_LEN
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Cow::Borrowed(value);
    }

    Cow::Owned(format!("{:016x}", rand::random::<u64>()))
}



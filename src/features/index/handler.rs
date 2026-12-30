use std::borrow::Cow;
use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::extractor::AuthUser;
use crate::models::{ProxyCidr, ProxyNode, ProxyUrl, ScheduleTask};

use super::assets::{self, NO_CACHE_CONTROL, StaticAsset};

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub database: &'static str,
}

#[derive(Debug, Serialize)]
pub struct OverviewResponse {
    pub total_nodes: usize,
    pub available_nodes: usize,
    pub total_cidrs: usize,
    pub enabled_cidrs: usize,
    pub total_urls: usize,
    pub enabled_urls: usize,
    pub total_tasks: usize,
    pub enabled_tasks: usize,
}

/// `GET /api/v1/health`（公开接口，供容器 HEALTHCHECK / 反向代理探活）
pub async fn health(State(mut db): State<toasty::Db>) -> AppResult<Json<HealthResponse>> {
    ScheduleTask::all()
        .first()
        .exec(&mut db)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "database healthcheck query failed");
            AppError::ServiceUnavailable("数据库连接不可用".to_string())
        })?;

    Ok(Json(HealthResponse {
        status: "ok",
        database: "ok",
    }))
}

/// `GET /api/v1/overview`（需鉴权：单次聚合返回总览统计数据）
pub async fn overview(
    _auth: AuthUser,
    State(mut db): State<toasty::Db>,
) -> AppResult<Json<OverviewResponse>> {
    let nodes = ProxyNode::all().exec(&mut db).await?;
    let mut node_availability: HashMap<String, bool> = HashMap::new();
    for node in nodes {
        node_availability
            .entry(node.proxy_url)
            .and_modify(|avail| *avail |= node.is_available)
            .or_insert(node.is_available);
    }
    let total_nodes = node_availability.len();
    let available_nodes = node_availability.values().filter(|&&avail| avail).count();

    let cidrs = ProxyCidr::all().exec(&mut db).await?;
    let total_cidrs = cidrs.len();
    let enabled_cidrs = cidrs.iter().filter(|c| c.enabled).count();

    let urls = ProxyUrl::all().exec(&mut db).await?;
    let total_urls = urls.len();
    let enabled_urls = urls.iter().filter(|u| u.enabled).count();

    let raw_tasks = ScheduleTask::all().exec(&mut db).await?;
    let total_tasks = raw_tasks.len();
    let enabled_tasks = raw_tasks.iter().filter(|t| t.enabled).count();

    Ok(Json(OverviewResponse {
        total_nodes,
        available_nodes,
        total_cidrs,
        enabled_cidrs,
        total_urls,
        enabled_urls,
        total_tasks,
        enabled_tasks,
    }))
}

/// Axum fallback 静态资源处理器：
/// - `/api/*` 路径永不回退至 `index.html`，始终返回规范 JSON 404；
/// - `/_app/immutable/*` 返回 1 年强缓存 `immutable` 头；
/// - 其余未命中静态文件的路径回退到 SPA `index.html`（`Cache-Control: no-cache`）。
pub async fn static_handler(uri: Uri) -> Response {
    let raw_path = uri.path();
    if raw_path == "/api" || raw_path.starts_with("/api/") {
        return AppError::NotFound(format!("API 路由不存在: {raw_path}")).into_response();
    }

    let trimmed = raw_path.trim_start_matches('/');
    if !trimmed.is_empty()
        && let Some(asset) = assets::get_asset(trimmed)
    {
        return build_asset_response(asset);
    }

    match assets::get_index_html() {
        Some(index_bytes) => build_html_response(index_bytes),
        None => (
            StatusCode::NOT_FOUND,
            "Frontend build artifacts not found. Run `cd web && bun install && bun run build` first.",
        )
            .into_response(),
    }
}

fn build_asset_response(asset: StaticAsset) -> Response {
    let mut response = (StatusCode::OK, asset.bytes).into_response();
    if let Ok(content_type) = HeaderValue::from_str(&asset.content_type) {
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, content_type);
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(asset.cache_control),
    );
    response
}

fn build_html_response(bytes: Cow<'static, [u8]>) -> Response {
    let mut response = (StatusCode::OK, bytes).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(NO_CACHE_CONTROL),
    );
    response
}

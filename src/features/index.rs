pub mod assets;
pub mod handler;

use axum::Router;
use axum::routing::get;

use crate::state::AppState;

/// 挂载在 `/api/v1` 下的系统级路由（健康检查与运行总览聚合）。
pub fn api_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(handler::health))
        .route("/overview", get(handler::overview))
}

/// 挂载在根路径的前端静态资源与 SPA 回退路由。
pub fn router() -> Router<AppState> {
    Router::new().fallback(handler::static_handler)
}

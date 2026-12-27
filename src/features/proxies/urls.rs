pub mod dto;
pub mod handler;

use axum::Router;
use axum::routing::{get, patch};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/proxy-urls", get(handler::list).post(handler::create))
        .route(
            "/proxy-urls/{id}",
            patch(handler::update).delete(handler::delete),
        )
}

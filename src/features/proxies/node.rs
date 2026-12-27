pub mod dto;
pub mod handler;
pub mod repo;

use axum::Router;
use axum::routing::{delete, get};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/proxy-nodes", get(handler::list))
        .route("/proxy-nodes/{id}", delete(handler::delete))
}

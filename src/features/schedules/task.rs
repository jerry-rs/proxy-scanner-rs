pub mod dto;
pub mod handler;
pub mod repo;

use axum::Router;
use axum::routing::{get, post};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/scheduled-tasks", get(handler::list).post(handler::create))
        .route(
            "/scheduled-tasks/{id}",
            get(handler::get_one)
                .patch(handler::update)
                .delete(handler::delete),
        )
        .route("/scheduled-tasks/{id}/run", post(handler::trigger_run))
}

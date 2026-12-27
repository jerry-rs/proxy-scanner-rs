pub mod dto;
pub mod handler;
pub mod jwt;
pub mod password;

use axum::Router;
use axum::routing::{get, post};

use crate::state::AppState;

pub use password::hash_password;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/config", get(handler::auth_config))
        .route("/auth/login", post(handler::login))
        .route("/auth/register", post(handler::register))
        .route("/auth/me", get(handler::me))
        .route("/auth/password", post(handler::change_password))
}

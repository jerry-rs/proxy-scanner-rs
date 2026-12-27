pub mod apps;
pub mod cidrs;
pub mod node;
pub mod urls;

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(apps::router())
        .merge(cidrs::router())
        .merge(node::router())
        .merge(urls::router())
}

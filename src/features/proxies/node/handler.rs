use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::error::{AppError, AppResult};
use crate::extractor::{AuthUser, ValidatedQuery};
use crate::features::proxies::node::dto::{ProxyNodeListResponse, ProxyNodeQuery};
use crate::features::proxies::node::repo;

/// `GET /api/v1/proxy-nodes`
pub async fn list(
    _auth: AuthUser,
    State(db): State<toasty::Db>,
    ValidatedQuery(query): ValidatedQuery<ProxyNodeQuery>,
) -> AppResult<Json<ProxyNodeListResponse>> {
    let parsed = query.into_parsed();
    let response = repo::list_proxy_nodes(&db, parsed).await?;
    Ok(Json(response))
}

/// `DELETE /api/v1/proxy-nodes/{id}`：删除指定代理节点。
pub async fn delete(
    auth: AuthUser,
    Path(id): Path<i64>,
    State(db): State<toasty::Db>,
) -> AppResult<StatusCode> {
    let deleted = repo::delete_node(&db, id).await?;
    if !deleted {
        return Err(AppError::NotFound(format!("代理节点 id={id} 不存在")));
    }

    tracing::info!(node_id = id, deleted_by = %auth.username, "proxy node deleted");
    Ok(StatusCode::NO_CONTENT)
}

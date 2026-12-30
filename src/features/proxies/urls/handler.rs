use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::db::retry_on_conflict;
use crate::error::{AppError, AppResult, is_unique_violation};
use crate::extractor::{AuthUser, ValidatedJson};
use crate::features::proxies::node::repo as proxy_node_repo;
use crate::features::proxies::urls::dto::{
    CreateProxyUrlRequest, ProxyUrlListResponse, ProxyUrlResponse, UpdateProxyUrlRequest,
    normalize_range_bytes,
};
use crate::models::ProxyUrl;

/// `GET /api/v1/proxy-urls`
pub async fn list(
    _auth: AuthUser,
    State(mut db): State<toasty::Db>,
) -> AppResult<Json<ProxyUrlListResponse>> {
    let urls = ProxyUrl::all()
        .order_by(ProxyUrl::fields().id().asc())
        .exec(&mut db)
        .await?;

    let items: Vec<_> = urls.into_iter().map(ProxyUrlResponse::from).collect();
    Ok(Json(ProxyUrlListResponse {
        total: items.len(),
        items,
    }))
}

/// `POST /api/v1/proxy-urls`
pub async fn create(
    _auth: AuthUser,
    State(db): State<toasty::Db>,
    ValidatedJson(payload): ValidatedJson<CreateProxyUrlRequest>,
) -> AppResult<(StatusCode, Json<ProxyUrlResponse>)> {
    let name = payload.name.trim().to_string();
    let description = payload
        .description
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let url = payload.url.trim().to_string();
    let range_bytes = normalize_range_bytes(payload.range_bytes);
    let timeout_secs = payload.timeout_secs;
    let enabled = payload.enabled;

    let created = retry_on_conflict(|| {
        let mut db = db.clone();
        let name = name.clone();
        let description = description.clone();
        let url = url.clone();
        let range_bytes = range_bytes.clone();
        async move {
            let mut builder = ProxyUrl::create()
                .name(name)
                .description(description)
                .url(url);
            if let Some(range) = range_bytes {
                builder = builder.range_bytes(range);
            }
            if let Some(timeout_secs) = timeout_secs {
                builder = builder.timeout_secs(timeout_secs);
            }
            if let Some(enabled) = enabled {
                builder = builder.enabled(enabled);
            }
            builder.exec(&mut db).await
        }
    })
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict(format!("代理网址 '{name}' 已存在"))
        } else {
            AppError::Database(err)
        }
    })?;

    Ok((StatusCode::CREATED, Json(ProxyUrlResponse::from(created))))
}

/// `PATCH /api/v1/proxy-urls/{id}`
pub async fn update(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(mut db): State<toasty::Db>,
    ValidatedJson(payload): ValidatedJson<UpdateProxyUrlRequest>,
) -> AppResult<Json<ProxyUrlResponse>> {
    let existing = ProxyUrl::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("代理网址 id={id} 不存在")))?;

    let next_name = payload
        .name
        .map(|raw| raw.trim().to_string())
        .unwrap_or(existing.name);
    let next_description = payload
        .description
        .map(|raw| raw.trim().to_string())
        .unwrap_or(existing.description);
    let next_url = payload
        .url
        .map(|raw| raw.trim().to_string())
        .unwrap_or(existing.url);
    let next_range = match payload.range_bytes {
        Some(opt) => normalize_range_bytes(opt),
        None => existing.range_bytes,
    };
    let next_timeout = payload.timeout_secs.unwrap_or(existing.timeout_secs);
    let next_enabled = payload.enabled.unwrap_or(existing.enabled);

    retry_on_conflict(|| {
        let mut db = db.clone();
        let next_name = next_name.clone();
        let next_description = next_description.clone();
        let next_url = next_url.clone();
        let next_range = next_range.clone();
        async move {
            ProxyUrl::update_by_id(id)
                .name(next_name)
                .description(next_description)
                .url(next_url)
                .range_bytes(next_range)
                .timeout_secs(next_timeout)
                .enabled(next_enabled)
                .exec(&mut db)
                .await
        }
    })
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict(format!("代理网址 '{next_name}' 已存在"))
        } else {
            AppError::Database(err)
        }
    })?;

    let updated = ProxyUrl::get_by_id(&mut db, id).await?;
    Ok(Json(ProxyUrlResponse::from(updated)))
}

/// `DELETE /api/v1/proxy-urls/{id}`
pub async fn delete(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(mut db): State<toasty::Db>,
) -> AppResult<StatusCode> {
    let exists = ProxyUrl::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .is_some();

    if !exists {
        return Err(AppError::NotFound(format!("代理网址 id={id} 不存在")));
    }

    proxy_node_repo::detach_or_delete_by_url(&db, id).await?;

    retry_on_conflict(|| {
        let mut db = db.clone();
        async move { ProxyUrl::delete_by_id(&mut db, id).await }
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

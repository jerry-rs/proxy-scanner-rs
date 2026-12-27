use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::db::retry_on_conflict;
use crate::error::{AppError, AppResult, is_unique_violation};
use crate::extractor::{AuthUser, ValidatedJson};
use crate::features::proxies::apps::dto::{
    CreateProxyAppRequest, ProxyAppListResponse, ProxyAppResponse, UpdateProxyAppRequest,
    normalize_ports,
};
use crate::models::ProxyApp;

/// `GET /api/v1/proxy-apps`
pub async fn list(
    _auth: AuthUser,
    State(mut db): State<toasty::Db>,
) -> AppResult<Json<ProxyAppListResponse>> {
    let apps = ProxyApp::all()
        .order_by(ProxyApp::fields().id().asc())
        .exec(&mut db)
        .await?;

    let items: Vec<_> = apps.into_iter().map(ProxyAppResponse::from).collect();
    Ok(Json(ProxyAppListResponse {
        total: items.len(),
        items,
    }))
}

/// `POST /api/v1/proxy-apps`
pub async fn create(
    _auth: AuthUser,
    State(db): State<toasty::Db>,
    ValidatedJson(payload): ValidatedJson<CreateProxyAppRequest>,
) -> AppResult<(StatusCode, Json<ProxyAppResponse>)> {
    let name = payload.name.trim().to_string();
    let description = payload
        .description
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let ports = normalize_ports(payload.ports);
    let enabled = payload.enabled;

    let created = retry_on_conflict(|| {
        let mut db = db.clone();
        let name = name.clone();
        let description = description.clone();
        let ports = ports.clone();
        async move {
            let mut builder = ProxyApp::create()
                .name(name)
                .description(description)
                .ports(ports);
            if let Some(enabled) = enabled {
                builder = builder.enabled(enabled);
            }
            builder.exec(&mut db).await
        }
    })
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict(format!("代理软件 '{name}' 已存在"))
        } else {
            AppError::Database(err)
        }
    })?;

    Ok((StatusCode::CREATED, Json(ProxyAppResponse::from(created))))
}

/// `PATCH /api/v1/proxy-apps/{id}`
pub async fn update(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(mut db): State<toasty::Db>,
    ValidatedJson(payload): ValidatedJson<UpdateProxyAppRequest>,
) -> AppResult<Json<ProxyAppResponse>> {
    let existing = ProxyApp::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("代理软件 id={id} 不存在")))?;

    let next_name = payload
        .name
        .map(|raw| raw.trim().to_string())
        .unwrap_or(existing.name);
    let next_description = payload
        .description
        .map(|raw| raw.trim().to_string())
        .unwrap_or(existing.description);
    let next_ports = payload.ports.map(normalize_ports).unwrap_or(existing.ports);
    let next_enabled = payload.enabled.unwrap_or(existing.enabled);

    retry_on_conflict(|| {
        let mut db = db.clone();
        let next_name = next_name.clone();
        let next_description = next_description.clone();
        let next_ports = next_ports.clone();
        async move {
            ProxyApp::update_by_id(id)
                .name(next_name)
                .description(next_description)
                .ports(next_ports)
                .enabled(next_enabled)
                .exec(&mut db)
                .await
        }
    })
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict(format!("代理软件 '{next_name}' 已存在"))
        } else {
            AppError::Database(err)
        }
    })?;

    let updated = ProxyApp::get_by_id(&mut db, id).await?;
    Ok(Json(ProxyAppResponse::from(updated)))
}

/// `DELETE /api/v1/proxy-apps/{id}`
pub async fn delete(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(mut db): State<toasty::Db>,
) -> AppResult<StatusCode> {
    let exists = ProxyApp::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .is_some();

    if !exists {
        return Err(AppError::NotFound(format!("代理软件 id={id} 不存在")));
    }

    retry_on_conflict(|| {
        let mut db = db.clone();
        async move { ProxyApp::delete_by_id(&mut db, id).await }
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

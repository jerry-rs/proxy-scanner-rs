use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::db::retry_on_conflict;
use crate::error::{AppError, AppResult, is_unique_violation};
use crate::extractor::{AuthUser, ValidatedJson};
use crate::features::proxies::cidrs::dto::{
    CreateProxyCidrRequest, ProxyCidrListResponse, ProxyCidrResponse, UpdateProxyCidrRequest,
    normalize_cidr,
};
use crate::models::ProxyCidr;
use crate::state::RunningScanCidr;

/// `GET /api/v1/proxy-cidrs`
pub async fn list(
    _auth: AuthUser,
    State(mut db): State<toasty::Db>,
    State(running_cidr): State<RunningScanCidr>,
) -> AppResult<Json<ProxyCidrListResponse>> {
    let cidrs = ProxyCidr::all()
        .order_by(ProxyCidr::fields().id().asc())
        .exec(&mut db)
        .await?;

    let items: Vec<_> = cidrs
        .into_iter()
        .map(|cidr| {
            let is_scanning = running_cidr.is_scanning(cidr.id);
            ProxyCidrResponse::from_model(cidr, is_scanning)
        })
        .collect();

    Ok(Json(ProxyCidrListResponse {
        total: items.len(),
        items,
    }))
}

/// `POST /api/v1/proxy-cidrs`
pub async fn create(
    _auth: AuthUser,
    State(db): State<toasty::Db>,
    ValidatedJson(payload): ValidatedJson<CreateProxyCidrRequest>,
) -> AppResult<(StatusCode, Json<ProxyCidrResponse>)> {
    let cidr = normalize_cidr(&payload.cidr);
    let rescan_delay_secs = payload.rescan_delay_secs;
    let enabled = payload.enabled;

    let created = retry_on_conflict(|| {
        let mut db = db.clone();
        let cidr = cidr.clone();
        async move {
            let mut builder = ProxyCidr::create()
                .cidr(cidr)
                .rescan_delay_secs(rescan_delay_secs);
            if let Some(enabled) = enabled {
                builder = builder.enabled(enabled);
            }
            builder.exec(&mut db).await
        }
    })
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict(format!("代理网段 '{cidr}' 已存在"))
        } else {
            AppError::Database(err)
        }
    })?;

    Ok((
        StatusCode::CREATED,
        Json(ProxyCidrResponse::from_model(created, false)),
    ))
}

/// `PATCH /api/v1/proxy-cidrs/{id}`
pub async fn update(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(mut db): State<toasty::Db>,
    State(running_cidr): State<RunningScanCidr>,
    ValidatedJson(payload): ValidatedJson<UpdateProxyCidrRequest>,
) -> AppResult<Json<ProxyCidrResponse>> {
    let existing = ProxyCidr::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("代理网段 id={id} 不存在")))?;

    let next_cidr = payload
        .cidr
        .as_deref()
        .map(normalize_cidr)
        .unwrap_or(existing.cidr);
    let next_enabled = payload.enabled.unwrap_or(existing.enabled);
    let next_delay = payload.rescan_delay_secs.unwrap_or(existing.rescan_delay_secs);

    retry_on_conflict(|| {
        let mut db = db.clone();
        let next_cidr = next_cidr.clone();
        async move {
            ProxyCidr::update_by_id(id)
                .cidr(next_cidr)
                .enabled(next_enabled)
                .rescan_delay_secs(next_delay)
                .exec(&mut db)
                .await
        }
    })
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict(format!("代理网段 '{next_cidr}' 已存在"))
        } else {
            AppError::Database(err)
        }
    })?;

    let updated = ProxyCidr::get_by_id(&mut db, id).await?;
    let is_scanning = running_cidr.is_scanning(updated.id);
    Ok(Json(ProxyCidrResponse::from_model(updated, is_scanning)))
}

/// `DELETE /api/v1/proxy-cidrs/{id}`
pub async fn delete(
    _auth: AuthUser,
    Path(id): Path<i64>,
    State(mut db): State<toasty::Db>,
) -> AppResult<StatusCode> {
    let exists = ProxyCidr::filter_by_id(id)
        .first()
        .exec(&mut db)
        .await?
        .is_some();

    if !exists {
        return Err(AppError::NotFound(format!("代理网段 id={id} 不存在")));
    }

    retry_on_conflict(|| {
        let mut db = db.clone();
        async move { ProxyCidr::delete_by_id(&mut db, id).await }
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

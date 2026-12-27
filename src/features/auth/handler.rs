use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use validator::Validate;

use crate::config::Config;
use crate::db::retry_on_conflict;
use crate::error::{AppError, AppResult, is_unique_violation};
use crate::extractor::{AuthUser, ValidatedJson};
use crate::features::auth::dto::{
    AuthConfigResponse, ChangePasswordRequest, LoginRequest, LoginResponse, RegisterRequest,
    UserResponse,
};
use crate::features::auth::jwt::issue_token;
use crate::features::auth::password::{hash_password, verify_password};
use crate::models::User;

/// `GET /api/v1/auth/config`（公开接口：返回是否开放公开注册等前端展示配置）
pub async fn auth_config(State(config): State<Arc<Config>>) -> Json<AuthConfigResponse> {
    Json(AuthConfigResponse {
        allow_registration: config.auth.allow_registration,
    })
}

/// `POST /api/v1/auth/login`（公开接口，由路由层 `tower_governor` 执行防爆破限流）
pub async fn login(
    State(mut db): State<toasty::Db>,
    State(config): State<Arc<Config>>,
    Json(payload): Json<LoginRequest>,
) -> AppResult<Json<LoginResponse>> {
    if payload.validate().is_err() {
        return Err(AppError::Unauthorized("用户名或密码错误".to_string()));
    }
    let username = payload.username.trim();

    let user = User::filter_by_username(username)
        .first()
        .exec(&mut db)
        .await?
        .ok_or_else(|| AppError::Unauthorized("用户名或密码错误".to_string()))?;

    if !user.is_active {
        return Err(AppError::Unauthorized("账号已被禁用".to_string()));
    }

    let matched = verify_password(payload.password, user.password_hash).await?;
    if !matched {
        return Err(AppError::Unauthorized("用户名或密码错误".to_string()));
    }

    let access_token = issue_token(&config.auth, user.id, &user.username, user.token_version)?;

    Ok(Json(LoginResponse {
        access_token,
        token_type: "Bearer",
        expires_in: config.auth.jwt_expires_in_secs,
    }))
}

/// `POST /api/v1/auth/register`（受 `ALLOW_REGISTRATION` 开关与路由层限流保护）
pub async fn register(
    State(mut db): State<toasty::Db>,
    State(config): State<Arc<Config>>,
    ValidatedJson(payload): ValidatedJson<RegisterRequest>,
) -> AppResult<(StatusCode, Json<LoginResponse>)> {
    if !config.auth.allow_registration {
        return Err(AppError::Forbidden(
            "当前系统已关闭公开注册，请联系管理员".to_string(),
        ));
    }

    let username = payload.username;

    if User::filter_by_username(&username)
        .first()
        .exec(&mut db)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict(format!("用户名 '{username}' 已被注册")));
    }

    let password_hash = hash_password(payload.password).await?;

    let created = retry_on_conflict(|| {
        let mut db = db.clone();
        let username = username.clone();
        let password_hash = password_hash.clone();
        async move {
            User::create()
                .username(username)
                .password_hash(password_hash)
                .exec(&mut db)
                .await
        }
    })
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            AppError::Conflict(format!("用户名 '{username}' 已被注册"))
        } else {
            AppError::Database(err)
        }
    })?;

    let access_token = issue_token(&config.auth, created.id, &created.username, created.token_version)?;
    tracing::info!(user_id = created.id, username = %created.username, "new user registered");

    Ok((
        StatusCode::CREATED,
        Json(LoginResponse {
            access_token,
            token_type: "Bearer",
            expires_in: config.auth.jwt_expires_in_secs,
        }),
    ))
}

/// `GET /api/v1/auth/me`（需鉴权）
pub async fn me(
    auth: AuthUser,
    State(mut db): State<toasty::Db>,
) -> AppResult<Json<UserResponse>> {
    let user = User::get_by_id(&mut db, auth.user_id).await?;
    Ok(Json(UserResponse::from(user)))
}

/// `POST /api/v1/auth/password`（需鉴权；改密同时自增 `token_version`，立即令所有旧 JWT 失效）
pub async fn change_password(
    auth: AuthUser,
    State(mut db): State<toasty::Db>,
    ValidatedJson(payload): ValidatedJson<ChangePasswordRequest>,
) -> AppResult<StatusCode> {
    let user = User::get_by_id(&mut db, auth.user_id).await?;
    let matched = verify_password(payload.current_password, user.password_hash).await?;
    if !matched {
        return Err(AppError::BadRequest("当前密码不正确".to_string()));
    }

    let new_hash = hash_password(payload.new_password).await?;
    let user_id = auth.user_id;
    let next_token_version = user.token_version.saturating_add(1);

    retry_on_conflict(|| {
        let mut db = db.clone();
        let new_hash = new_hash.clone();
        async move {
            User::update_by_id(user_id)
                .password_hash(new_hash)
                .token_version(next_token_version)
                .exec(&mut db)
                .await
        }
    })
    .await?;

    tracing::info!(
        user_id,
        username = %auth.username,
        token_version = next_token_version,
        "user updated password and invalidated previous tokens"
    );
    Ok(StatusCode::NO_CONTENT)
}

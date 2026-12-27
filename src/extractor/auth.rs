use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;

use crate::config::Config;
use crate::error::AppError;
use crate::features::auth::jwt::verify_token;
use crate::models::User;

/// 已通过 JWT 鉴权的当前登录用户提取器。
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: i64,
    pub username: String,
}

impl<S> FromRequestParts<S> for AuthUser
where
    Arc<Config>: FromRef<S>,
    toasty::Db: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("缺少 Authorization 请求头".to_string()))?;

        let token = auth_header
            .trim()
            .split_once(char::is_whitespace)
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, rest)| rest.trim())
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                AppError::Unauthorized("Authorization 格式必须为 Bearer <token>".to_string())
            })?;

        let config = Arc::<Config>::from_ref(state);
        let claims = verify_token(&config.auth, token)?;

        let mut db = toasty::Db::from_ref(state);
        let user = User::filter_by_id(claims.sub)
            .first()
            .exec(&mut db)
            .await?
            .ok_or_else(|| AppError::Unauthorized("用户不存在或已失效".to_string()))?;

        if !user.is_active {
            return Err(AppError::Unauthorized("账号已被禁用".to_string()));
        }

        if user.token_version != claims.ver {
            return Err(AppError::Unauthorized(
                "登录凭证已失效，请重新登录".to_string(),
            ));
        }

        Ok(Self {
            user_id: user.id,
            username: user.username,
        })
    }
}

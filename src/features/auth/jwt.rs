use anyhow::Context;
use jiff::Timestamp;
use jsonwebtoken::{Algorithm, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};

use crate::config::AuthConfig;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// 用户 ID。
    pub sub: i64,
    /// 用户名。
    pub username: String,
    /// 用户令牌版本号（修改密码后自增，令历史 Token 立即失效）。
    #[serde(default)]
    pub ver: i64,
    /// 签发时间戳（Unix 秒）。
    pub iat: u64,
    /// 过期时间戳（Unix 秒）。
    pub exp: u64,
}

/// 为指定用户签发 HS256 JWT。
pub fn issue_token(
    auth: &AuthConfig,
    user_id: i64,
    username: &str,
    token_version: i64,
) -> anyhow::Result<String> {
    let now_secs = u64::try_from(Timestamp::now().as_second().max(0))
        .context("系统时间戳异常")?;
    let exp = now_secs
        .checked_add(auth.jwt_expires_in_secs)
        .context("JWT 过期时间溢出")?;

    let claims = Claims {
        sub: user_id,
        username: username.to_string(),
        ver: token_version,
        iat: now_secs,
        exp,
    };

    encode(&Header::new(Algorithm::HS256), &claims, &auth.encoding_key)
        .context("签发 JWT 失败")
}

/// 校验并解析 Bearer JWT，过期或签名无效时统一返回 `401 Unauthorized`。
pub fn verify_token(auth: &AuthConfig, token: &str) -> AppResult<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    validation.leeway = 5;

    let data = decode::<Claims>(token, &auth.decoding_key, &validation)
        .map_err(|_| AppError::Unauthorized("认证令牌无效或已过期，请重新登录".to_string()))?;

    Ok(data.claims)
}

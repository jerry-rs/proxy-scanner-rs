use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::extractor::deserialize_double_option;
use crate::models::ProxyUrl;
use crate::validate::{
    validate_not_blank, validate_range_bytes, validate_trimmed_max_64, validate_trimmed_max_255,
    validate_url,
};

#[derive(Debug, Serialize)]
pub struct ProxyUrlResponse {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub url: String,
    pub range_bytes: Option<String>,
    pub timeout_secs: u32,
    pub enabled: bool,
}

impl From<ProxyUrl> for ProxyUrlResponse {
    fn from(model: ProxyUrl) -> Self {
        Self {
            id: model.id,
            name: model.name,
            description: model.description,
            url: model.url,
            range_bytes: model.range_bytes,
            timeout_secs: model.timeout_secs,
            enabled: model.enabled,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProxyUrlListResponse {
    pub total: usize,
    pub items: Vec<ProxyUrlResponse>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct CreateProxyUrlRequest {
    #[validate(
        custom(function = "validate_not_blank", message = "代理网址名称 name 不能为空"),
        custom(
            function = "validate_trimmed_max_64",
            message = "代理网址名称 name 长度不能超过 64 个字符"
        )
    )]
    pub name: String,
    #[validate(custom(
        function = "validate_trimmed_max_255",
        message = "代理网址用途说明 description 长度不能超过 255 个字符"
    ))]
    pub description: Option<String>,
    #[validate(custom(function = "validate_url"))]
    pub url: String,
    #[validate(custom(function = "validate_range_bytes"))]
    pub range_bytes: Option<String>,
    #[validate(range(min = 1, max = 300, message = "timeout_secs 必须在 1 到 300 秒之间"))]
    pub timeout_secs: Option<u32>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct UpdateProxyUrlRequest {
    #[validate(
        custom(function = "validate_not_blank", message = "代理网址名称 name 不能为空"),
        custom(
            function = "validate_trimmed_max_64",
            message = "代理网址名称 name 长度不能超过 64 个字符"
        )
    )]
    pub name: Option<String>,
    #[validate(custom(
        function = "validate_trimmed_max_255",
        message = "代理网址用途说明 description 长度不能超过 255 个字符"
    ))]
    pub description: Option<String>,
    #[validate(custom(function = "validate_url"))]
    pub url: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    #[validate(custom(function = "validate_range_bytes"))]
    pub range_bytes: Option<Option<String>>,
    #[validate(range(min = 1, max = 300, message = "timeout_secs 必须在 1 到 300 秒之间"))]
    pub timeout_secs: Option<u32>,
    pub enabled: Option<bool>,
}

/// 规范化已通过校验的可选 HTTP Range 字节范围（剥离 `bytes=` 前缀，空白串归为 `None`）。
pub fn normalize_range_bytes(raw: Option<String>) -> Option<String> {
    let value = raw?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = trimmed.strip_prefix("bytes=").unwrap_or(trimmed).trim();
    (!normalized.is_empty()).then(|| normalized.to_string())
}

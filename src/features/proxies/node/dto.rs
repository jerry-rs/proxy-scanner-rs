use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::{ProxyNode, ProxyProtocol};
use crate::validate::{validate_available, validate_protocol};

#[derive(Debug, Clone, Serialize)]
pub struct ProxyNodeResponse {
    pub id: i64,
    pub url_id: Option<i64>,
    pub url_name: Option<String>,
    pub proxy_url: String,
    pub ip: String,
    pub protocol: ProxyProtocol,
    pub is_available: bool,
    pub speed_kbps: f64,
    pub latency_ms: Option<u32>,
    pub last_checked_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

impl ProxyNodeResponse {
    pub fn from_model(model: ProxyNode, url_name: Option<String>) -> Self {
        Self {
            id: model.id,
            url_id: model.url_id,
            url_name,
            proxy_url: model.proxy_url,
            ip: model.ip,
            protocol: model.protocol,
            is_available: model.is_available,
            speed_kbps: model.speed_kbps,
            latency_ms: model.latency_ms,
            last_checked_at: model.last_checked_at,
            created_at: model.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProxyNodeListResponse {
    pub total: usize,
    pub items: Vec<ProxyNodeResponse>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ProxyNodeQuery {
    #[validate(range(min = 1, message = "url_id 参数必须大于 0"))]
    pub url_id: Option<i64>,
    #[validate(custom(function = "validate_available"))]
    pub available: Option<String>,
    #[validate(custom(function = "validate_protocol"))]
    pub protocol: Option<String>,
    #[validate(range(max = 100_000, message = "offset 参数不能超过 100000"))]
    pub offset: Option<usize>,
    #[validate(range(min = 1, max = 10_000, message = "limit 参数必须在 1 到 10000 之间"))]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvailableFilter {
    True,
    False,
    All,
}

#[derive(Debug, Clone)]
pub struct ParsedProxyNodeQuery {
    pub url_id: Option<i64>,
    pub available: AvailableFilter,
    pub protocol: Option<ProxyProtocol>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

impl ProxyNodeQuery {
    /// 将已通过 `validator` 校验的查询参数转换为规范化结构。
    pub fn into_parsed(self) -> ParsedProxyNodeQuery {
        let available = match self.available.as_deref().map(str::trim) {
            Some("false" | "FALSE" | "0") => AvailableFilter::False,
            Some("all" | "ALL") => AvailableFilter::All,
            _ => AvailableFilter::True,
        };

        let protocol = match self.protocol.as_deref().map(|p| p.trim().to_ascii_lowercase()).as_deref() {
            Some("http") => Some(ProxyProtocol::Http),
            Some("socks5") => Some(ProxyProtocol::Socks5),
            _ => None,
        };

        ParsedProxyNodeQuery {
            url_id: self.url_id,
            available,
            protocol,
            offset: self.offset,
            limit: self.limit,
        }
    }
}

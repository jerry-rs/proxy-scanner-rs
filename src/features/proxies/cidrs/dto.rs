use std::str::FromStr;

use ipnetwork::IpNetwork;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::ProxyCidr;
use crate::validate::validate_cidr;

#[derive(Debug, Serialize)]
pub struct ProxyCidrResponse {
    pub id: i64,
    pub cidr: String,
    pub enabled: bool,
    pub rescan_delay_secs: i64,
    pub last_completed_at: Option<Timestamp>,
    pub is_scanning: bool,
}

impl ProxyCidrResponse {
    pub fn from_model(model: ProxyCidr, is_scanning: bool) -> Self {
        Self {
            id: model.id,
            cidr: model.cidr,
            enabled: model.enabled,
            rescan_delay_secs: model.rescan_delay_secs,
            last_completed_at: model.last_completed_at,
            is_scanning,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProxyCidrListResponse {
    pub total: usize,
    pub items: Vec<ProxyCidrResponse>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct CreateProxyCidrRequest {
    #[validate(custom(function = "validate_cidr"))]
    pub cidr: String,
    pub enabled: Option<bool>,
    #[validate(range(min = 1, message = "冷却等待时间 rescan_delay_secs 必须大于 0"))]
    pub rescan_delay_secs: i64,
}

#[derive(Debug, Deserialize, Validate)]
pub struct UpdateProxyCidrRequest {
    #[validate(custom(function = "validate_cidr"))]
    pub cidr: Option<String>,
    pub enabled: Option<bool>,
    #[validate(range(min = 1, message = "冷却等待时间 rescan_delay_secs 必须大于 0"))]
    pub rescan_delay_secs: Option<i64>,
}

/// 规范化已通过校验的 CIDR 字符串。
pub fn normalize_cidr(raw: &str) -> String {
    let trimmed = raw.trim();
    IpNetwork::from_str(trimmed)
        .map(|network| network.to_string())
        .unwrap_or_else(|_| trimmed.to_string())
}

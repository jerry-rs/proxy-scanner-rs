use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::ProxyApp;
use crate::validate::{
    validate_not_blank, validate_ports, validate_trimmed_max_64, validate_trimmed_max_255,
};

#[derive(Debug, Serialize)]
pub struct ProxyAppResponse {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub ports: Vec<u16>,
    pub enabled: bool,
}

impl From<ProxyApp> for ProxyAppResponse {
    fn from(model: ProxyApp) -> Self {
        Self {
            id: model.id,
            name: model.name,
            description: model.description,
            ports: model.ports,
            enabled: model.enabled,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProxyAppListResponse {
    pub total: usize,
    pub items: Vec<ProxyAppResponse>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct CreateProxyAppRequest {
    #[validate(
        custom(function = "validate_not_blank", message = "代理软件名称 name 不能为空"),
        custom(
            function = "validate_trimmed_max_64",
            message = "代理软件名称 name 长度不能超过 64 个字符"
        )
    )]
    pub name: String,
    #[validate(custom(
        function = "validate_trimmed_max_255",
        message = "代理软件说明 description 长度不能超过 255 个字符"
    ))]
    pub description: Option<String>,
    #[validate(custom(function = "validate_ports"))]
    pub ports: Vec<u16>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct UpdateProxyAppRequest {
    #[validate(
        custom(function = "validate_not_blank", message = "代理软件名称 name 不能为空"),
        custom(
            function = "validate_trimmed_max_64",
            message = "代理软件名称 name 长度不能超过 64 个字符"
        )
    )]
    pub name: Option<String>,
    #[validate(custom(
        function = "validate_trimmed_max_255",
        message = "代理软件说明 description 长度不能超过 255 个字符"
    ))]
    pub description: Option<String>,
    #[validate(custom(function = "validate_ports"))]
    pub ports: Option<Vec<u16>>,
    pub enabled: Option<bool>,
}

/// 对已通过校验的端口列表去重并升序排列。
pub fn normalize_ports(ports: Vec<u16>) -> Vec<u16> {
    ports.into_iter().collect::<BTreeSet<_>>().into_iter().collect()
}

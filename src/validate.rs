use std::borrow::Cow;
use std::collections::BTreeSet;
use std::str::FromStr;

use ipnetwork::IpNetwork;
use url::Url;
use validator::ValidationError;

use crate::features::auth::dto::ChangePasswordRequest;
use crate::features::schedules::task::repo::normalize_and_validate_cron;

// ---------------------------------------------------------------------------
// 通用文本校验
// ---------------------------------------------------------------------------

pub fn validate_not_blank(raw: &str) -> Result<(), ValidationError> {
    if raw.trim().is_empty() {
        return Err(ValidationError::new("blank"));
    }
    Ok(())
}

pub fn validate_trimmed_max_64(raw: &str) -> Result<(), ValidationError> {
    if raw.trim().len() > 64 {
        return Err(ValidationError::new("max_len_64"));
    }
    Ok(())
}

pub fn validate_trimmed_max_255(raw: &str) -> Result<(), ValidationError> {
    if raw.trim().len() > 255 {
        return Err(ValidationError::new("max_len_255"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 认证相关校验
// ---------------------------------------------------------------------------

pub fn validate_username_chars(raw: &str) -> Result<(), ValidationError> {
    if !raw
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(ValidationError::new("username_chars"));
    }
    Ok(())
}

pub fn validate_change_password_diff(req: &ChangePasswordRequest) -> Result<(), ValidationError> {
    if req.current_password == req.new_password {
        return Err(ValidationError::new("password_unchanged"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 代理软件 / 网段 / 网址 / 节点校验
// ---------------------------------------------------------------------------

pub fn validate_ports(ports: &[u16]) -> Result<(), ValidationError> {
    if ports.is_empty() {
        return Err(
            ValidationError::new("ports_empty").with_message(Cow::Borrowed("端口列表不能为空")),
        );
    }

    let mut unique_ports = BTreeSet::new();
    for &port in ports {
        if port == 0 {
            return Err(
                ValidationError::new("port_zero")
                    .with_message(Cow::Borrowed("端口号必须在 1 到 65535 之间")),
            );
        }
        unique_ports.insert(port);
    }

    if unique_ports.len() > 64 {
        return Err(
            ValidationError::new("ports_too_many")
                .with_message(Cow::Borrowed("单个代理软件最多配置 64 个端口")),
        );
    }

    Ok(())
}

/// 校验 CIDR 格式合法性，并防止过大的 IPv6 网段导致无效扫描爆炸。
pub fn validate_cidr(raw: &str) -> Result<(), ValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(
            ValidationError::new("cidr_empty").with_message(Cow::Borrowed("CIDR 网段不能为空")),
        );
    }

    let network = IpNetwork::from_str(trimmed).map_err(|err| {
        ValidationError::new("cidr_invalid")
            .with_message(Cow::Owned(format!("非法 CIDR 格式 '{trimmed}': {err}")))
    })?;

    match network {
        IpNetwork::V4(v4) if v4.prefix() < 8 => {
            return Err(
                ValidationError::new("cidr_v4_prefix")
                    .with_message(Cow::Borrowed("IPv4 网段前缀长度不能小于 /8")),
            );
        }
        IpNetwork::V6(v6) if v6.prefix() < 112 => {
            return Err(
                ValidationError::new("cidr_v6_prefix").with_message(Cow::Borrowed(
                    "IPv6 网段前缀长度不能小于 /112（单网段最多 65536 个地址）",
                )),
            );
        }
        _ => {}
    }

    Ok(())
}

pub fn validate_url(raw: &str) -> Result<(), ValidationError> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|err| {
        ValidationError::new("url_invalid")
            .with_message(Cow::Owned(format!("非法 url '{trimmed}': {err}")))
    })?;

    match parsed.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(
                ValidationError::new("url_scheme").with_message(Cow::Owned(format!(
                    "url 仅支持 http/https 协议，当前为 '{scheme}'"
                ))),
            );
        }
    }

    if parsed.host_str().is_none() {
        return Err(
            ValidationError::new("url_host")
                .with_message(Cow::Borrowed("url 必须包含有效主机名")),
        );
    }

    Ok(())
}

pub fn validate_range_bytes(raw: &str) -> Result<(), ValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }

    let normalized = trimmed.strip_prefix("bytes=").unwrap_or(trimmed).trim();
    let Some((start_str, end_str)) = normalized.split_once('-') else {
        return Err(
            ValidationError::new("range_bytes_format").with_message(Cow::Owned(format!(
                "非法 range_bytes 格式 '{trimmed}'，示例: '0-2097151'"
            ))),
        );
    };

    let start: u64 = start_str.parse().map_err(|_| {
        ValidationError::new("range_bytes_start")
            .with_message(Cow::Owned(format!("非法 range_bytes 起始偏移 '{start_str}'")))
    })?;

    if !end_str.is_empty() {
        let end: u64 = end_str.parse().map_err(|_| {
            ValidationError::new("range_bytes_end")
                .with_message(Cow::Owned(format!("非法 range_bytes 结束偏移 '{end_str}'")))
        })?;
        if end < start {
            return Err(
                ValidationError::new("range_bytes_order")
                    .with_message(Cow::Borrowed("range_bytes 结束偏移不能小于起始偏移")),
            );
        }
    }

    Ok(())
}

pub fn validate_available(raw: &str) -> Result<(), ValidationError> {
    match raw.trim() {
        "" | "true" | "TRUE" | "1" | "false" | "FALSE" | "0" | "all" | "ALL" => Ok(()),
        other => Err(
            ValidationError::new("available_invalid").with_message(Cow::Owned(format!(
                "非法的 available 参数值 '{other}'，可选值为 true / false / all"
            ))),
        ),
    }
}

pub fn validate_protocol(raw: &str) -> Result<(), ValidationError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "http" | "socks5" => Ok(()),
        other => Err(
            ValidationError::new("protocol_invalid").with_message(Cow::Owned(format!(
                "非法的 protocol 参数值 '{other}'，可选值为 http / socks5"
            ))),
        ),
    }
}

// ---------------------------------------------------------------------------
// 定时调度相关校验
// ---------------------------------------------------------------------------

pub fn validate_runner_key(raw: &str) -> Result<(), ValidationError> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let Some(first) = trimmed.chars().next() else {
        return Err(
            ValidationError::new("key_empty")
                .with_message(Cow::Borrowed("运行函数标识 runner_key 不能为空")),
        );
    };
    if trimmed.len() > 64 {
        return Err(
            ValidationError::new("key_too_long")
                .with_message(Cow::Borrowed("运行函数标识 runner_key 长度不能超过 64 个字符")),
        );
    }
    if !first.is_ascii_alphanumeric()
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '_' | '-' | '.'))
    {
        return Err(ValidationError::new("key_chars").with_message(Cow::Borrowed(
            "运行函数标识 runner_key 须以字母或数字开头，仅允许小写字母、数字及 _ - .",
        )));
    }
    Ok(())
}

pub fn validate_cron_expr(raw: &str) -> Result<(), ValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    normalize_and_validate_cron(trimmed)
        .map(|_| ())
        .map_err(|msg| ValidationError::new("cron_expr_invalid").with_message(Cow::Owned(msg)))
}

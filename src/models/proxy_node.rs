use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::ProxyUrl;

/// 代理节点协议类型（Toasty 嵌入式单列枚举，按 `snake_case` 持久化为 `"http"` / `"socks5"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, toasty::Embed)]
#[serde(rename_all = "snake_case")]
pub enum ProxyProtocol {
    Http,
    Socks5,
}

impl ProxyProtocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Socks5 => "socks5",
        }
    }
}

/// 已发现的局域网代理节点表（`proxy_nodes`）。
///
/// 通过外键 `url_id` 关联 `proxy_urls.id`，并按 `(proxy_url, url_id)` 联合唯一：
/// - 刚被网段扫描发现、尚未测速时，`url_id = None`（单条占位记录）；
/// - 测速任务运行后，按每个启用的代理网址独立记录一条 `(proxy_url, Some(url_id))` 结果。
#[derive(Debug, toasty::Model)]
#[table = "proxy_nodes"]
#[unique(proxy_url, url_id)]
pub struct ProxyNode {
    #[key]
    #[auto]
    pub id: i64,

    /// 关联的代理网址 ID（外键关联 `proxy_urls.id`；尚未测速的新发现节点为 `None`）。
    #[index]
    pub url_id: Option<i64>,

    #[belongs_to(key = url_id, references = id)]
    pub target_url: toasty::Deferred<Option<ProxyUrl>>,

    /// 代理主机 IP 地址（IPv4 / IPv6）。
    pub ip: String,

    #[index]
    pub proxy_url: String,

    pub protocol: ProxyProtocol,

    /// 节点针对当前 `url_id`（或未测速占位）是否可用。
    #[default(true)]
    pub is_available: bool,

    /// 最近一轮测速的下载速度（KB/s）。
    #[default(0.0)]
    pub speed_kbps: f64,

    /// 最近一轮测速的首包延迟 TTFB（毫秒）。
    pub latency_ms: Option<u32>,

    pub last_checked_at: Option<Timestamp>,

    #[auto]
    pub created_at: Timestamp,
}

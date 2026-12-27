use jiff::Timestamp;
use serde::{Deserialize, Serialize};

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
#[derive(Debug, toasty::Model)]
#[table = "proxy_nodes"]
pub struct ProxyNode {
    #[key]
    #[auto]
    pub id: i64,
    
    /// 代理主机 IP 地址（IPv4 / IPv6）。
    pub ip: String,

    #[unique]
    pub proxy_url: String,

    pub protocol: ProxyProtocol,

    /// 节点整体是否可用（任意启用的测速 URL 通过即为 `true`）。
    #[default(true)]
    pub is_available: bool,

    /// 最近一轮测速的最佳下载速度（KB/s）。
    #[default(0.0)]
    pub speed_kbps: f64,

    /// 最近一轮测速的最低首包延迟 TTFB（毫秒）。
    pub latency_ms: Option<u32>,

    pub last_checked_at: Option<Timestamp>,

    #[auto]
    pub created_at: Timestamp,
}

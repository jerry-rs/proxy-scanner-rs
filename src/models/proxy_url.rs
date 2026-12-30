use crate::models::ProxyNode;

/// 代理网址配置表（`proxy_urls`）。
#[derive(Debug, toasty::Model)]
#[table = "proxy_urls"]
pub struct ProxyUrl {
    #[key]
    #[auto]
    pub id: i64,

    #[unique]
    pub name: String,

    /// 用途说明。
    pub description: String,

    pub url: String,

    /// 可选 HTTP Range 字节范围（如 `"0-2097151"` 表示仅下载前 2MB）。
    pub range_bytes: Option<String>,

    #[default(10)]
    pub timeout_secs: u32,

    #[default(true)]
    pub enabled: bool,

    #[has_many(pair = target_url)]
    pub proxy_nodes: toasty::Deferred<Vec<ProxyNode>>,
}

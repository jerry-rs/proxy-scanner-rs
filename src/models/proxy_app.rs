/// 代理软件及其探测端口配置表（`proxy_apps`）。
#[derive(Debug, toasty::Model)]
#[table = "proxy_apps"]
pub struct ProxyApp {
    #[key]
    #[auto]
    pub id: i64,

    /// 代理软件名称（唯一，例如 `Clash`、`v2rayN`、`Shadowsocks`）。
    #[unique]
    pub name: String,

    /// 说明信息。
    pub description: String,

    /// 该代理软件常用监听端口列表。
    pub ports: Vec<u16>,

    /// 是否参与局域网网段扫描。
    #[default(true)]
    pub enabled: bool,
}

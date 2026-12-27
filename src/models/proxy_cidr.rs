use jiff::Timestamp;

/// 局域网网段探测配置表（`proxy_cidrs`）。
/// 探测端口由 `proxy_apps` 表中所有已启用的代理软件统一汇总提供。
#[derive(Debug, toasty::Model)]
#[table = "proxy_cidrs"]
pub struct ProxyCidr {
    #[key]
    #[auto]
    pub id: i64,

    #[unique]
    pub cidr: String,

    #[default(true)]
    pub enabled: bool,

    /// 该网段扫描完成后的冷却等待时间（秒）。
    pub rescan_delay_secs: i64,

    /// 上次扫描全部完成的时间；首次创建为 `None`。
    pub last_completed_at: Option<Timestamp>,
}

use jiff::Timestamp;

/// 系统管理员/用户表（`users`）。
#[derive(Debug, toasty::Model)]
#[table = "users"]
pub struct User {
    #[key]
    #[auto]
    pub id: i64,

    #[unique]
    pub username: String,

    pub password_hash: String,

    #[default(true)]
    pub is_active: bool,

    /// 令牌版本号：修改密码或强制下线时自增，使此前签发的 JWT 立即失效。
    #[default(0)]
    pub token_version: i64,

    #[auto]
    pub created_at: Timestamp,
}

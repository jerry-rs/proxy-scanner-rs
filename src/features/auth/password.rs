use anyhow::{Context, anyhow};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};

/// 在独立阻塞线程池中执行 Argon2id 密码哈希，避免阻塞 Tokio 异步工作线程。
pub async fn hash_password(password: String) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|err| anyhow!("Argon2 密码哈希计算失败: {err}"))
    })
    .await
    .context("Argon2 哈希任务调度失败")?
}

/// 在独立阻塞线程池中校验明文密码与 Argon2 PHC 哈希是否匹配。
pub async fn verify_password(password: String, password_hash: String) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || {
        let parsed_hash = PasswordHash::new(&password_hash)
            .map_err(|err| anyhow!("解析存储的密码哈希失败: {err}"))?;

        match Argon2::default().verify_password(password.as_bytes(), &parsed_hash) {
            Ok(()) => Ok(true),
            Err(argon2::password_hash::Error::PasswordInvalid) => Ok(false),
            Err(err) => Err(anyhow!("Argon2 密码校验失败: {err}")),
        }
    })
    .await
    .context("Argon2 校验任务调度失败")?
}

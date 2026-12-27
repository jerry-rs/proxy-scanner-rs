use std::time::Duration;

use anyhow::Context;

/// 请求服务健康检查接口（供 `healthcheck` CLI 子命令与 Docker `HEALTHCHECK` 调用）。
pub async fn run_healthcheck(url: &str) -> anyhow::Result<()> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(4))
        .build()
        .context("初始化健康检查 HTTP 客户端失败")?;

    let resp = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("请求健康检查地址 {url} 失败"))?;

    if !resp.status().is_success() {
        anyhow::bail!("健康检查返回非 2xx 状态码: {}", resp.status());
    }

    Ok(())
}

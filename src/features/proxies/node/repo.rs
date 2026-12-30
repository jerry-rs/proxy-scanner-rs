use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp};

use crate::db::retry_on_conflict;
use crate::error::AppResult;
use crate::features::proxies::node::dto::{
    AvailableFilter, ParsedProxyNodeQuery, ProxyNodeListResponse, ProxyNodeResponse,
};
use crate::models::{ProxyNode, ProxyProtocol, ProxyUrl};

/// 代理节点针对单个代理网址的测速结果。
#[derive(Debug, Clone, Copy)]
pub struct ProxyNodeTestResult {
    pub url_id: i64,
    pub is_available: bool,
    pub speed_kbps: f64,
    pub latency_ms: Option<u32>,
    pub checked_at: Timestamp,
}

/// 跨切片共用的原子 Upsert：扫描器发现有效代理节点时调用，内置 MVCC 冲突重试。
/// - 若该 `proxy_url` 尚无记录，则创建一条 `url_id = None` 的待测速占位记录；
/// - 若该 `proxy_url` 已存在记录，则同步更新所有关联行的 `ip` 与 `protocol`，保留既有测速结果。
pub async fn upsert_discovered(
    db: &toasty::Db,
    ip: &str,
    proxy_url: &str,
    protocol: ProxyProtocol,
) -> toasty::Result<ProxyNode> {
    let ip = ip.to_string();
    let proxy_url = proxy_url.to_string();

    retry_on_conflict(|| {
        let mut db = db.clone();
        let ip = ip.clone();
        let proxy_url = proxy_url.clone();
        async move {
            let existing = ProxyNode::filter_by_proxy_url(&proxy_url)
                .exec(&mut db)
                .await?;
            if !existing.is_empty() {
                for row in &existing {
                    if row.ip != ip || row.protocol != protocol {
                        ProxyNode::update_by_id(row.id)
                            .ip(ip.clone())
                            .protocol(protocol)
                            .exec(&mut db)
                            .await?;
                    }
                }
                return ProxyNode::get_by_id(&mut db, existing[0].id).await;
            }

            ProxyNode::create()
                .ip(ip)
                .proxy_url(proxy_url)
                .protocol(protocol)
                .exec(&mut db)
                .await
        }
    })
    .await
}

/// 测速完成后按 `(proxy_url, url_id)` 原子写入每个代理网址的测速结果，
/// 并清理该代理地址历史遗留的 `url_id = None` 待测速占位行。
pub async fn save_test_results(
    db: &toasty::Db,
    ip: &str,
    proxy_url: &str,
    protocol: ProxyProtocol,
    results: &[ProxyNodeTestResult],
) -> toasty::Result<()> {
    if results.is_empty() {
        return Ok(());
    }

    let ip = ip.to_string();
    let proxy_url = proxy_url.to_string();
    let results = results.to_vec();

    retry_on_conflict(|| {
        let mut db = db.clone();
        let ip = ip.clone();
        let proxy_url = proxy_url.clone();
        let results = results.clone();
        async move {
            for res in &results {
                ProxyNode::upsert_by_proxy_url_and_url_id(proxy_url.clone(), res.url_id)
                    .ip(ip.clone())
                    .protocol(protocol)
                    .is_available(res.is_available)
                    .speed_kbps(res.speed_kbps)
                    .latency_ms(res.latency_ms)
                    .last_checked_at(res.checked_at)
                    .exec(&mut db)
                    .await?;
            }

            let placeholders: Vec<i64> = ProxyNode::filter_by_proxy_url(&proxy_url)
                .exec(&mut db)
                .await?
                .into_iter()
                .filter(|row| row.url_id.is_none())
                .map(|row| row.id)
                .collect();

            for placeholder_id in placeholders {
                ProxyNode::delete_by_id(&mut db, placeholder_id).await?;
            }

            Ok(())
        }
    })
    .await
}

/// 删除指定 `ProxyUrl` 前清理其外键关联的 `ProxyNode` 行：
/// - 若该代理地址还有其他网址的记录，直接删除指向被删 `url_id` 的行；
/// - 若该行是该代理地址唯一记录，则重置为 `url_id = None` 待测速占位，避免已发现代理丢失。
pub async fn detach_or_delete_by_url(db: &toasty::Db, url_id: i64) -> toasty::Result<usize> {
    let mut reader = db.clone();
    let linked_rows = ProxyNode::filter_by_url_id(url_id).exec(&mut reader).await?;
    if linked_rows.is_empty() {
        return Ok(0);
    }

    let mut delete_ids = Vec::new();
    let mut reset_ids = Vec::new();

    for row in linked_rows {
        let siblings = ProxyNode::filter_by_proxy_url(&row.proxy_url)
            .exec(&mut reader)
            .await?;
        let has_other_row = siblings.iter().any(|other| other.id != row.id);
        if has_other_row {
            delete_ids.push(row.id);
        } else {
            reset_ids.push(row.id);
        }
    }

    let affected = delete_ids.len() + reset_ids.len();
    retry_on_conflict(|| {
        let mut db = db.clone();
        let delete_ids = delete_ids.clone();
        let reset_ids = reset_ids.clone();
        async move {
            let mut tx = db.transaction().await?;
            for id in &delete_ids {
                ProxyNode::delete_by_id(&mut tx, *id).await?;
            }
            for id in &reset_ids {
                ProxyNode::update_by_id(*id)
                    .url_id(None)
                    .is_available(true)
                    .speed_kbps(0.0)
                    .latency_ms(None)
                    .last_checked_at(None)
                    .exec(&mut tx)
                    .await?;
            }
            tx.commit().await?;
            Ok(())
        }
    })
    .await?;

    Ok(affected)
}

/// 删除指定代理节点记录；返回 `Ok(false)` 表示记录不存在。
pub async fn delete_node(db: &toasty::Db, node_id: i64) -> toasty::Result<bool> {
    let mut reader = db.clone();
    let exists = ProxyNode::filter_by_id(node_id)
        .first()
        .exec(&mut reader)
        .await?
        .is_some();
    if !exists {
        return Ok(false);
    }

    retry_on_conflict(|| {
        let mut db = db.clone();
        async move { ProxyNode::delete_by_id(&mut db, node_id).await }
    })
    .await?;

    Ok(true)
}

/// 清理长期完全不可用的失联代理节点（按 `proxy_url` 聚合判断：仅当某代理在所有网址上均不可用
/// 且最近检测/创建时间早于阈值时，才将其全部关联行一并清理），返回清理的记录条数。
pub async fn prune_unavailable_nodes(db: &toasty::Db, stale_after_secs: i64) -> toasty::Result<usize> {
    let cutoff = Timestamp::now()
        .checked_sub(SignedDuration::from_secs(stale_after_secs.max(1)))
        .unwrap_or(Timestamp::MIN);

    let mut reader = db.clone();
    let all_nodes = ProxyNode::all().exec(&mut reader).await?;

    let mut grouped: HashMap<String, Vec<ProxyNode>> = HashMap::new();
    for node in all_nodes {
        grouped.entry(node.proxy_url.clone()).or_default().push(node);
    }

    let mut stale_ids = Vec::new();
    let mut pruned_endpoints = 0usize;
    for rows in grouped.into_values() {
        if rows.iter().any(|row| row.is_available) {
            continue;
        }
        let latest_ts = rows
            .iter()
            .map(|row| row.last_checked_at.unwrap_or(row.created_at))
            .max()
            .unwrap_or(Timestamp::MIN);
        if latest_ts <= cutoff {
            pruned_endpoints += 1;
            stale_ids.extend(rows.into_iter().map(|row| row.id));
        }
    }

    if stale_ids.is_empty() {
        return Ok(0);
    }

    let pruned = retry_on_conflict(|| {
        let mut db = db.clone();
        let ids = stale_ids.clone();
        async move {
            let mut tx = db.transaction().await?;
            for node_id in &ids {
                ProxyNode::delete_by_id(&mut tx, *node_id).await?;
            }
            tx.commit().await?;
            Ok(ids.len())
        }
    })
    .await?;

    tracing::info!(
        pruned_rows = pruned,
        pruned_endpoints,
        stale_after_secs,
        "pruned stale unavailable proxy nodes"
    );

    Ok(pruned)
}

/// 查询 `ProxyNode` 列表，支持按代理网址（`url_id`）、可用状态与协议筛选，
/// 按可用性、下载速度与延迟排序并完成分页裁剪。
pub async fn list_proxy_nodes(
    db: &toasty::Db,
    query: ParsedProxyNodeQuery,
) -> AppResult<ProxyNodeListResponse> {
    let mut reader = db.clone();

    let url_names: HashMap<i64, String> = ProxyUrl::all()
        .exec(&mut reader)
        .await?
        .into_iter()
        .map(|u| (u.id, u.name))
        .collect();

    let mut node_query = ProxyNode::all();
    if let Some(url_id) = query.url_id {
        node_query = node_query.filter(ProxyNode::fields().url_id().eq(url_id));
    }
    if let Some(protocol) = query.protocol {
        node_query = node_query.filter(ProxyNode::fields().protocol().eq(protocol));
    }
    match query.available {
        AvailableFilter::True => {
            node_query = node_query.filter(ProxyNode::fields().is_available().eq(true));
        }
        AvailableFilter::False => {
            node_query = node_query.filter(ProxyNode::fields().is_available().eq(false));
        }
        AvailableFilter::All => {}
    }

    let mut nodes = node_query.exec(&mut reader).await?;
    nodes.sort_by(|a, b| {
        b.is_available
            .cmp(&a.is_available)
            .then_with(|| b.speed_kbps.total_cmp(&a.speed_kbps))
            .then_with(|| {
                a.latency_ms
                    .unwrap_or(u32::MAX)
                    .cmp(&b.latency_ms.unwrap_or(u32::MAX))
            })
            .then_with(|| b.last_checked_at.cmp(&a.last_checked_at))
            .then_with(|| a.id.cmp(&b.id))
    });

    let total = nodes.len();
    let items = nodes
        .into_iter()
        .skip(query.offset.unwrap_or(0))
        .take(query.limit.unwrap_or(usize::MAX))
        .map(|node| {
            let url_name = node.url_id.and_then(|id| url_names.get(&id).cloned());
            ProxyNodeResponse::from_model(node, url_name)
        })
        .collect();

    Ok(ProxyNodeListResponse { total, items })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::error::is_unique_violation;
    use crate::models::ProxyCidr;

    #[tokio::test]
    async fn upsert_discovered_and_per_url_filtering_work_end_to_end() -> anyhow::Result<()> {
        let mut db = db::init_db("turso::memory:").await?;

        let cf = ProxyUrl::create()
            .name("cloudflare")
            .description("Cloudflare 测速")
            .url("https://speed.cloudflare.com/__down?bytes=2097152")
            .timeout_secs(10)
            .enabled(true)
            .exec(&mut db)
            .await?;
        let yt = ProxyUrl::create()
            .name("youtube")
            .description("YouTube 测速")
            .url("https://www.youtube.com/")
            .timeout_secs(10)
            .enabled(true)
            .exec(&mut db)
            .await?;

        // 1. 首次扫描发现：插入 url_id = None 的待测速占位行
        let created = upsert_discovered(
            &db,
            "192.168.1.10",
            "http://192.168.1.10:7890",
            ProxyProtocol::Http,
        )
        .await?;
        assert!(created.url_id.is_none());
        assert!(created.is_available);
        assert_eq!(created.speed_kbps, 0.0);
        assert_eq!(created.ip, "192.168.1.10");
        assert_eq!(created.protocol, ProxyProtocol::Http);

        // 重复发现仅更新协议，不产生重复占位行
        let updated = upsert_discovered(
            &db,
            "192.168.1.10",
            "http://192.168.1.10:7890",
            ProxyProtocol::Socks5,
        )
        .await?;
        assert_eq!(updated.id, created.id);
        assert_eq!(updated.protocol, ProxyProtocol::Socks5);

        // 2. 测速完成：写入每个启用代理网址的结果并清理占位行
        let now = Timestamp::now();
        save_test_results(
            &db,
            "192.168.1.10",
            "http://192.168.1.10:7890",
            ProxyProtocol::Socks5,
            &[
                ProxyNodeTestResult {
                    url_id: cf.id,
                    is_available: true,
                    speed_kbps: 2048.5,
                    latency_ms: Some(45),
                    checked_at: now,
                },
                ProxyNodeTestResult {
                    url_id: yt.id,
                    is_available: false,
                    speed_kbps: 0.0,
                    latency_ms: None,
                    checked_at: now,
                },
            ],
        )
        .await?;

        // 占位行已被清理，表中仅剩 2 条按网址拆分的结果
        let all_for_node = ProxyNode::filter_by_proxy_url("http://192.168.1.10:7890")
            .exec(&mut db)
            .await?;
        assert_eq!(all_for_node.len(), 2);

        // 3. 按 cloudflare + available=true 筛选命中
        let cf_ok = list_proxy_nodes(
            &db,
            ParsedProxyNodeQuery {
                url_id: Some(cf.id),
                available: AvailableFilter::True,
                protocol: Some(ProxyProtocol::Socks5),
                offset: None,
                limit: None,
            },
        )
        .await?;
        assert_eq!(cf_ok.total, 1);
        assert_eq!(cf_ok.items[0].url_id, Some(cf.id));
        assert_eq!(cf_ok.items[0].url_name.as_deref(), Some("cloudflare"));
        assert_eq!(cf_ok.items[0].speed_kbps, 2048.5);
        assert_eq!(cf_ok.items[0].latency_ms, Some(45));

        // 4. 按 youtube + available=true 筛选为 0；available=false 命中 1 条
        let yt_ok = list_proxy_nodes(
            &db,
            ParsedProxyNodeQuery {
                url_id: Some(yt.id),
                available: AvailableFilter::True,
                protocol: None,
                offset: None,
                limit: None,
            },
        )
        .await?;
        assert_eq!(yt_ok.total, 0);

        let yt_fail = list_proxy_nodes(
            &db,
            ParsedProxyNodeQuery {
                url_id: Some(yt.id),
                available: AvailableFilter::False,
                protocol: None,
                offset: None,
                limit: None,
            },
        )
        .await?;
        assert_eq!(yt_fail.total, 1);
        assert_eq!(yt_fail.items[0].url_name.as_deref(), Some("youtube"));

        // 5. 删除 cloudflare 网址后仅删掉 cloudflare 行；再删 youtube 后最后一行重置为待测速占位
        assert_eq!(detach_or_delete_by_url(&db, cf.id).await?, 1);
        let remaining = ProxyNode::filter_by_proxy_url("http://192.168.1.10:7890")
            .exec(&mut db)
            .await?;
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].url_id, Some(yt.id));

        assert_eq!(detach_or_delete_by_url(&db, yt.id).await?, 1);
        let reset = ProxyNode::filter_by_proxy_url("http://192.168.1.10:7890")
            .exec(&mut db)
            .await?;
        assert_eq!(reset.len(), 1);
        assert!(reset[0].url_id.is_none());
        assert!(reset[0].last_checked_at.is_none());

        // 验证 ProxyCidr.cidr 唯一索引生效
        ProxyCidr::create()
            .cidr("192.168.1.0/24")
            .rescan_delay_secs(600)
            .exec(&mut db)
            .await?;
        let dup_err = ProxyCidr::create()
            .cidr("192.168.1.0/24")
            .rescan_delay_secs(600)
            .exec(&mut db)
            .await
            .expect_err("duplicate cidr should fail unique index");
        assert!(is_unique_violation(&dup_err), "got: {dup_err}");

        Ok(())
    }
}

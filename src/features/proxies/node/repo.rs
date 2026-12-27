use jiff::{SignedDuration, Timestamp};

use crate::db::retry_on_conflict;
use crate::error::AppResult;
use crate::features::proxies::node::dto::{
    AvailableFilter, ParsedProxyNodeQuery, ProxyNodeListResponse, ProxyNodeResponse,
};
use crate::models::{ProxyNode, ProxyProtocol};

/// 跨切片共用的原子 Upsert：扫描器发现有效代理节点时调用，内置 MVCC 冲突重试。
/// 若节点为新发现则写入默认状态与 `created_at`；若已存在则更新协议类型且保留既有测速结果。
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
            ProxyNode::upsert_by_proxy_url(proxy_url)
                .ip(ip)
                .protocol(protocol)
                .exec(&mut db)
                .await
        }
    })
    .await
}

/// 测速完成后原子更新节点可用性、最佳下载速度、最低延迟与最后检测时间。
pub async fn update_probe_result(
    db: &toasty::Db,
    node_id: i64,
    is_available: bool,
    speed_kbps: f64,
    latency_ms: Option<u32>,
    checked_at: Timestamp,
) -> toasty::Result<()> {
    retry_on_conflict(|| {
        let mut db = db.clone();
        async move {
            ProxyNode::update_by_id(node_id)
                .is_available(is_available)
                .speed_kbps(speed_kbps)
                .latency_ms(latency_ms)
                .last_checked_at(checked_at)
                .exec(&mut db)
                .await
        }
    })
    .await
}

/// 删除指定代理节点；返回 `Ok(false)` 表示节点不存在。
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

/// 清理长期不可用的失联代理节点，返回本次清理的节点数量。
pub async fn prune_unavailable_nodes(db: &toasty::Db, stale_after_secs: i64) -> toasty::Result<usize> {
    let cutoff = Timestamp::now()
        .checked_sub(SignedDuration::from_secs(stale_after_secs.max(1)))
        .unwrap_or(Timestamp::MIN);

    let mut reader = db.clone();
    let unavailable_nodes = ProxyNode::all()
        .filter(ProxyNode::fields().is_available().eq(false))
        .exec(&mut reader)
        .await?;

    let stale_ids: Vec<i64> = unavailable_nodes
        .into_iter()
        .filter(|node| node.last_checked_at.unwrap_or(node.created_at) <= cutoff)
        .map(|node| node.id)
        .collect();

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

    tracing::info!(pruned, stale_after_secs, "pruned stale unavailable proxy nodes");

    Ok(pruned)
}

/// 查询 `ProxyNode` 列表，按可用性、下载速度与延迟排序并完成分页裁剪。
pub async fn list_proxy_nodes(
    db: &toasty::Db,
    query: ParsedProxyNodeQuery,
) -> AppResult<ProxyNodeListResponse> {
    let mut reader = db.clone();

    let mut node_query = ProxyNode::all();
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
        .map(ProxyNodeResponse::from)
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
    async fn upsert_discovered_applies_defaults_and_filters_by_protocol_enum() -> anyhow::Result<()>
    {
        let mut db = db::init_db("turso::memory:").await?;

        let created = upsert_discovered(
            &db,
            "192.168.1.10",
            "http://192.168.1.10:7890",
            ProxyProtocol::Http,
        )
        .await?;
        assert!(created.is_available);
        assert_eq!(created.speed_kbps, 0.0);
        assert_eq!(created.ip, "192.168.1.10");
        assert_eq!(created.protocol, ProxyProtocol::Http);

        let updated = upsert_discovered(
            &db,
            "192.168.1.10",
            "http://192.168.1.10:7890",
            ProxyProtocol::Socks5,
        )
        .await?;
        assert_eq!(updated.id, created.id);
        assert_eq!(updated.ip, "192.168.1.10");
        assert_eq!(updated.protocol, ProxyProtocol::Socks5);

        let socks = list_proxy_nodes(
            &db,
            ParsedProxyNodeQuery {
                available: AvailableFilter::True,
                protocol: Some(ProxyProtocol::Socks5),
                offset: None,
                limit: None,
            },
        )
        .await?;
        assert_eq!(socks.total, 1);
        assert_eq!(socks.items[0].protocol, ProxyProtocol::Socks5);

        let http = list_proxy_nodes(
            &db,
            ParsedProxyNodeQuery {
                available: AvailableFilter::True,
                protocol: Some(ProxyProtocol::Http),
                offset: None,
                limit: None,
            },
        )
        .await?;
        assert_eq!(http.total, 0);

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

DROP INDEX "index_probe_targets_by_name";
-- #[toasty::breakpoint]
ALTER TABLE "probe_targets" RENAME TO "proxy_urls";
-- #[toasty::breakpoint]
ALTER TABLE "proxy_urls" RENAME COLUMN "test_url" TO "url";
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_proxy_urls_by_name" ON "proxy_urls" ("name");
-- #[toasty::breakpoint]
ALTER TABLE "proxy_nodes" ADD COLUMN "ip" TEXT NOT NULL DEFAULT '';
-- #[toasty::breakpoint]
UPDATE "proxy_nodes"
SET "ip" = CASE
    WHEN instr("proxy_url", '://') > 0 THEN
        CASE
            WHEN substr(substr("proxy_url", instr("proxy_url", '://') + 3), 1, 1) = '['
                 AND instr(substr("proxy_url", instr("proxy_url", '://') + 3), ']') > 2 THEN
                substr(
                    substr("proxy_url", instr("proxy_url", '://') + 3),
                    2,
                    instr(substr("proxy_url", instr("proxy_url", '://') + 3), ']') - 2
                )
            WHEN instr(substr("proxy_url", instr("proxy_url", '://') + 3), ':') > 1 THEN
                substr(
                    substr("proxy_url", instr("proxy_url", '://') + 3),
                    1,
                    instr(substr("proxy_url", instr("proxy_url", '://') + 3), ':') - 1
                )
            ELSE substr("proxy_url", instr("proxy_url", '://') + 3)
        END
    ELSE ''
END
WHERE "ip" = '';
-- #[toasty::breakpoint]
ALTER TABLE "proxy_nodes" ADD COLUMN "speed_kbps" REAL NOT NULL DEFAULT 0.0;
-- #[toasty::breakpoint]
ALTER TABLE "proxy_nodes" ADD COLUMN "latency_ms" INTEGER;
-- #[toasty::breakpoint]
UPDATE "proxy_nodes"
SET
    "speed_kbps" = COALESCE((
        SELECT MAX(m."speed_kbps")
        FROM "probe_metrics" m
        WHERE m."proxy_node_id" = "proxy_nodes"."id" AND m."is_available" = 1
    ), 0.0),
    "latency_ms" = (
        SELECT MIN(m."latency_ms")
        FROM "probe_metrics" m
        WHERE m."proxy_node_id" = "proxy_nodes"."id" AND m."is_available" = 1 AND m."latency_ms" IS NOT NULL
    );
-- #[toasty::breakpoint]
DROP TABLE "probe_metrics";
-- #[toasty::breakpoint]
DROP INDEX "index_proxy_nodes_by_is_available";
-- #[toasty::breakpoint]
DELETE FROM "proxy_cidrs"
WHERE "id" NOT IN (
    SELECT MIN("id") FROM "proxy_cidrs" GROUP BY "cidr"
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_proxy_cidrs_by_cidr" ON "proxy_cidrs" ("cidr");
-- #[toasty::breakpoint]
UPDATE "schedule_runners"
SET
    "runner_key" = 'proxy_cidr_scan',
    "name" = CASE WHEN "name" = '局域网网段扫描' THEN '代理网段扫描' ELSE "name" END,
    "description" = CASE WHEN "description" = '按冷却周期巡检启用的局域网网段，并发探测可用代理节点' THEN '按冷却周期扫描启用的代理网段，发现可用代理节点' ELSE "description" END
WHERE "runner_key" = 'cidr_scan';
-- #[toasty::breakpoint]
UPDATE "schedule_runners"
SET
    "runner_key" = 'proxy_node_test',
    "name" = CASE WHEN "name" = '代理多目标探测测速' THEN '代理节点测速' ELSE "name" END,
    "description" = CASE WHEN "description" = '对已发现的代理节点执行多目标流式下载测速与可用性聚合' THEN '使用启用的代理网址对代理节点执行流式测速与可用性检测' ELSE "description" END
WHERE "runner_key" = 'probe_speed_test';
-- #[toasty::breakpoint]
UPDATE "schedule_runners"
SET
    "runner_key" = 'proxy_node_prune',
    "name" = CASE WHEN "name" = '清理失联代理节点' THEN '代理节点清理' ELSE "name" END
WHERE "runner_key" = 'prune_stale_nodes';

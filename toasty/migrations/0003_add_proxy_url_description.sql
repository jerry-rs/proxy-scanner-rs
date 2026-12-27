ALTER TABLE "proxy_urls" ADD COLUMN "description" TEXT NOT NULL DEFAULT '';
-- #[toasty::breakpoint]
UPDATE "proxy_urls"
SET "description" = CASE "name"
    WHEN 'cloudflare' THEN 'Cloudflare 官方 Anycast 带宽测速（2MB）'
    WHEN 'huggingface' THEN 'AI 模型大文件下载测速（前 2MB）'
    WHEN 'youtube' THEN 'YouTube 流媒体访问连通性检测'
    WHEN 'google' THEN 'Google 零流量 204 连通性与首包延迟检测'
    WHEN 'github' THEN 'GitHub 访问连通性检测'
    WHEN 'cachefly' THEN 'CacheFly 通用 CDN 下载测速（前 2MB）'
    WHEN 'hetzner' THEN 'Hetzner 欧洲节点大文件下载测速（前 2MB）'
    WHEN 'telegram' THEN 'Telegram 可达性检测'
    ELSE "description"
END
WHERE "description" = '';

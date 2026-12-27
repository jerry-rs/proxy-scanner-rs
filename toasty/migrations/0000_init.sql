CREATE TABLE "proxy_nodes" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "proxy_url" TEXT NOT NULL,
    "protocol" TEXT NOT NULL,
    "is_available" BOOLEAN NOT NULL,
    "last_checked_at" TEXT,
    "created_at" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_proxy_nodes_by_proxy_url" ON "proxy_nodes" ("proxy_url");
-- #[toasty::breakpoint]
CREATE INDEX "index_proxy_nodes_by_is_available" ON "proxy_nodes" ("is_available");
-- #[toasty::breakpoint]
CREATE TABLE "probe_targets" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "name" TEXT NOT NULL,
    "test_url" TEXT NOT NULL,
    "range_bytes" TEXT,
    "timeout_secs" INTEGER NOT NULL,
    "enabled" BOOLEAN NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_probe_targets_by_name" ON "probe_targets" ("name");
-- #[toasty::breakpoint]
CREATE TABLE "proxy_apps" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "name" TEXT NOT NULL,
    "description" TEXT NOT NULL,
    "ports" TEXT NOT NULL,
    "enabled" BOOLEAN NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_proxy_apps_by_name" ON "proxy_apps" ("name");
-- #[toasty::breakpoint]
CREATE TABLE "probe_metrics" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "proxy_node_id" INTEGER NOT NULL,
    "probe_target_id" INTEGER NOT NULL,
    "is_available" BOOLEAN NOT NULL,
    "speed_kbps" REAL NOT NULL,
    "latency_ms" INTEGER,
    "checked_at" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_probe_metrics_by_proxy_node_id_and_probe_target_id" ON "probe_metrics" ("proxy_node_id", "probe_target_id");
-- #[toasty::breakpoint]
CREATE INDEX "index_probe_metrics_by_proxy_node_id" ON "probe_metrics" ("proxy_node_id");
-- #[toasty::breakpoint]
CREATE INDEX "index_probe_metrics_by_probe_target_id" ON "probe_metrics" ("probe_target_id");
-- #[toasty::breakpoint]
CREATE TABLE "users" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "username" TEXT NOT NULL,
    "password_hash" TEXT NOT NULL,
    "is_active" BOOLEAN NOT NULL,
    "token_version" INTEGER NOT NULL,
    "created_at" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_users_by_username" ON "users" ("username");
-- #[toasty::breakpoint]
CREATE TABLE "proxy_cidrs" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "cidr" TEXT NOT NULL,
    "enabled" BOOLEAN NOT NULL,
    "rescan_delay_secs" INTEGER NOT NULL,
    "last_completed_at" TEXT
);
-- #[toasty::breakpoint]
CREATE TABLE "schedule_tasks" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "task_key" TEXT NOT NULL,
    "handler_key" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "description" TEXT NOT NULL,
    "enabled" BOOLEAN NOT NULL,
    "schedule_type" TEXT NOT NULL,
    "interval_secs" INTEGER NOT NULL,
    "cron_expr" TEXT,
    "status" TEXT NOT NULL,
    "last_started_at" TEXT,
    "last_finished_at" TEXT,
    "next_run_at" TEXT,
    "run_count" INTEGER NOT NULL,
    "last_error" TEXT,
    "created_at" TEXT NOT NULL,
    "updated_at" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_schedule_tasks_by_task_key" ON "schedule_tasks" ("task_key");

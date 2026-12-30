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
CREATE TABLE "proxy_cidrs" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "cidr" TEXT NOT NULL,
    "enabled" BOOLEAN NOT NULL,
    "rescan_delay_secs" INTEGER NOT NULL,
    "last_completed_at" TEXT
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_proxy_cidrs_by_cidr" ON "proxy_cidrs" ("cidr");
-- #[toasty::breakpoint]
CREATE TABLE "proxy_urls" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "name" TEXT NOT NULL,
    "description" TEXT NOT NULL,
    "url" TEXT NOT NULL,
    "range_bytes" TEXT,
    "timeout_secs" INTEGER NOT NULL,
    "enabled" BOOLEAN NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_proxy_urls_by_name" ON "proxy_urls" ("name");
-- #[toasty::breakpoint]
CREATE TABLE "proxy_nodes" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "url_id" INTEGER,
    "ip" TEXT NOT NULL,
    "proxy_url" TEXT NOT NULL,
    "protocol" TEXT NOT NULL,
    "is_available" BOOLEAN NOT NULL,
    "speed_kbps" REAL NOT NULL,
    "latency_ms" INTEGER,
    "last_checked_at" TEXT,
    "created_at" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_proxy_nodes_by_proxy_url_and_url_id" ON "proxy_nodes" ("proxy_url", "url_id");
-- #[toasty::breakpoint]
CREATE INDEX "index_proxy_nodes_by_url_id" ON "proxy_nodes" ("url_id");
-- #[toasty::breakpoint]
CREATE INDEX "index_proxy_nodes_by_proxy_url" ON "proxy_nodes" ("proxy_url");
-- #[toasty::breakpoint]
CREATE TABLE "schedule_runners" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "runner_key" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "description" TEXT NOT NULL,
    "enabled" BOOLEAN NOT NULL,
    "created_at" TEXT NOT NULL,
    "updated_at" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_schedule_runners_by_runner_key" ON "schedule_runners" ("runner_key");
-- #[toasty::breakpoint]
CREATE TABLE "schedule_tasks" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "runner_id" INTEGER NOT NULL,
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
CREATE INDEX "index_schedule_tasks_by_runner_id" ON "schedule_tasks" ("runner_id");
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_schedule_tasks_by_name" ON "schedule_tasks" ("name");

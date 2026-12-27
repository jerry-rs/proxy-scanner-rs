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
INSERT INTO "schedule_runners" (
    "runner_key",
    "name",
    "description",
    "enabled",
    "created_at",
    "updated_at"
)
SELECT
    CASE WHEN trim("handler_key") = '' THEN lower(trim("task_key")) ELSE lower(trim("handler_key")) END,
    CASE WHEN trim("handler_key") = '' THEN lower(trim("task_key")) ELSE lower(trim("handler_key")) END,
    '',
    1,
    MIN("created_at"),
    MAX("updated_at")
FROM "schedule_tasks"
GROUP BY CASE WHEN trim("handler_key") = '' THEN lower(trim("task_key")) ELSE lower(trim("handler_key")) END;
-- #[toasty::breakpoint]
CREATE TABLE "__schedule_tasks_new" (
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
INSERT INTO "__schedule_tasks_new" (
    "id",
    "runner_id",
    "name",
    "description",
    "enabled",
    "schedule_type",
    "interval_secs",
    "cron_expr",
    "status",
    "last_started_at",
    "last_finished_at",
    "next_run_at",
    "run_count",
    "last_error",
    "created_at",
    "updated_at"
)
SELECT
    t."id",
    r."id",
    t."name",
    t."description",
    t."enabled",
    CASE WHEN lower(trim(t."schedule_type")) = 'interval' THEN 'fixed_delay' ELSE lower(trim(t."schedule_type")) END,
    t."interval_secs",
    t."cron_expr",
    t."status",
    t."last_started_at",
    t."last_finished_at",
    t."next_run_at",
    t."run_count",
    t."last_error",
    t."created_at",
    t."updated_at"
FROM "schedule_tasks" t
INNER JOIN "schedule_runners" r
    ON r."runner_key" = CASE WHEN trim(t."handler_key") = '' THEN lower(trim(t."task_key")) ELSE lower(trim(t."handler_key")) END;
-- #[toasty::breakpoint]
DROP TABLE "schedule_tasks";
-- #[toasty::breakpoint]
ALTER TABLE "__schedule_tasks_new" RENAME TO "schedule_tasks";
-- #[toasty::breakpoint]
CREATE INDEX "index_schedule_tasks_by_runner_id" ON "schedule_tasks" ("runner_id");
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_schedule_tasks_by_name" ON "schedule_tasks" ("name");

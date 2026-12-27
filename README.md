# proxy-scanner-rs

高性能局域网 Clash 代理扫描与多目标测速服务（单文件二进制），基于 **Rust + Axum + Toasty (Turso) + SvelteKit** 构建。

后端使用 Rust 异步运行时并发扫描局域网网段、探测 HTTP/SOCKS5 代理并验证真实可用性；前端使用 SvelteKit 构建并静态嵌入二进制中，开箱即用，无需额外部署前端资源文件。

## 功能特性

- **局域网代理扫描**
  - 按配置的 CIDR 网段并发进行 TCP 端口探测，汇总所有已启用代理软件的监听端口。
  - 优先进行 **HTTP CONNECT** 握手探测，失败后自动回退 **SOCKS5 无认证握手 + CONNECT 隧道验证**，准确识别 `http` / `socks5` 协议并过滤假阳性端口。
  - 支持网段冷却时间（`rescan_delay_secs`），全量扫描为 256 并发（可配置）。
- **多目标流式测速**
  - 通过已发现的代理节点请求多个可配置测速 URL（支持 HTTP `Range` 仅下载前 N 字节，节省流量）。
  - 流式统计下载速度（KB/s）与首包延迟 TTFB（ms），任意启用目标通过即标记节点可用，并记录最佳速度与最低延迟。
- **数据库驱动的定时任务调度**
  - 内置运行函数（`proxy_cidr_scan` / `proxy_node_test` / `proxy_node_prune`），支持绑定多条任务实例。
  - 支持 **固定延迟（fixed_delay）** 与 **Cron 表达式** 两种调度模式，支持手动立即触发、任务启停与运行状态/错误追踪。
  - 调度器按最近 `next_run_at` 动态睡眠，支持 panic 隔离、写库失败退避、优雅停机与在途任务状态回写。
  - 自动清理连续超过 7 天不可用的失效节点。
- **认证与安全**
  - JWT 鉴权（Argon2 密码哈希、`token_version` 改密后旧令牌立即失效）。
  - 默认关闭公开注册（`ALLOW_REGISTRATION=false`），首次启动自动创建管理员账号。
  - 基于 `tower_governor` GCRA 令牌桶的按客户端 IP 全局限流，并定期清理过期 IP 状态。
  - 启动期配置 fail-fast 校验；请求日志透传/生成 `x-request-id`，不记录 query string。
- **现代化 Web 管理界面**
  - 登录 / 注册、总览看板、代理软件、网段、测速网址、节点列表、定时任务与运行函数管理。
  - 前端构建产物通过 `rust-embed` 嵌入二进制，支持 SPA 回退、Brotli/Gzip 压缩与静态资源缓存策略。
- **运维友好**
  - 单二进制部署，内置 SQLite/Turso 嵌入式数据库与自动迁移（Toasty 迁移脚本已编译进二进制）。
  - 提供 `healthcheck` 子命令供 Docker `HEALTHCHECK` 与探活脚本使用。
  - 优雅停机（SIGINT/SIGTERM），等待在途定时任务完成状态回写。

## 技术栈

| 层次 | 技术 |
| --- | --- |
| 语言 / 运行时 | Rust 2024 edition、Tokio |
| Web 框架 | Axum 0.8、tower-http、tower_governor |
| 数据库 | Toasty 0.12 + turso-driver-turso（嵌入式 SQLite，自动迁移） |
| 认证 | jsonwebtoken、argon2 |
| 调度 | jiff + jiff-cron，自定义数据库驱动调度器 |
| 前端 | SvelteKit 3 / Svelte 5、Tailwind CSS 4、bits-ui / shadcn-svelte、Bun |
| 嵌入 | rust-embed（嵌入式前端资源与迁移脚本） |

## 快速开始

### 环境要求

- Rust 工具链（stable，edition 2024；仓库 Dockerfile 使用 `rust:1.101.0`）
- [Bun](https://bun.sh)（`build.rs` 会在编译期调用 Bun 构建前端并嵌入二进制；也可通过 `BUN` 环境变量指定路径）
- 可选：`gcc`/`clang`/`cmake`/`pkg-config` 等本地编译依赖（首次编译 Turso 相关 crate 时需要）

### 本地运行

```bash
# 1. 复制并按需修改配置
cp .env.example .env

# 2. 开发运行（首次会自动执行 bun install 并构建前端，然后启动后端）
make dev
# 等价于 cargo run

# 3. 浏览器访问
open http://127.0.0.1:8080
```

默认管理员账号：`admin` / `admin123456`（仅在 `users` 表为空时创建，请在首次登录后及时修改密码）。

### 前端热更新开发

```bash
# 终端 1：仅启动后端（跳过前端构建，需已存在 web/build）
make dev-backend

# 终端 2：启动 Vite 开发服务器（/api 代理到 http://127.0.0.1:8080）
make dev-web
```

### 生产构建

```bash
make build
# 产物：target/release/pscan（单文件二进制，已内嵌前端与数据库迁移）
```

## 配置说明

所有配置项同时支持 **环境变量**（可写入 `.env`）与 **命令行参数**（`--kebab-case`），启动时统一校验，非法配置将立即退出。

| 环境变量 | 默认值 | 说明 |
| --- | --- | --- |
| `BIND_ADDR` | `0.0.0.0:8080` | HTTP 服务监听地址 |
| `DATABASE_URL` | `turso:./data/proxy_scanner.db` | Turso 数据库连接地址（支持 `turso::memory:`） |
| `JWT_SECRET` | 内置默认值（启动告警） | JWT 签名密钥，至少 32 个字符；生产环境务必显式设置随机密钥 |
| `JWT_EXPIRES_IN_SECS` | `21600` | JWT 有效期（秒，默认 6 小时） |
| `ADMIN_USERNAME` | `admin` | 初始管理员用户名（仅 `users` 表为空时生效） |
| `ADMIN_PASSWORD` | `admin123456` | 初始管理员密码（至少 6 个字符） |
| `ALLOW_REGISTRATION` | `false` | 是否允许公开注册新账号（`true` / `false`） |
| `RATE_LIMIT_PER_SEC` | `20` | 单 IP 每秒稳定补充请求数（1..=10000） |
| `RATE_LIMIT_BURST` | `100` | 单 IP 最大突发请求数（1..=100000） |
| `RATE_LIMIT_CLEANUP_INTERVAL_SECS` | `60` | 清理过期限流 IP 状态的间隔（1..=86400） |
| `SCAN_POLL_INTERVAL_SECS` | `10800` | 首次初始化的网段扫描任务默认间隔（秒，3 小时） |
| `SCAN_MAX_CONCURRENCY` | `256` | 网段扫描最大并发探测数 |
| `SCAN_TCP_TIMEOUT_MS` | `500` | TCP 连接探测超时（毫秒，100..=10000） |
| `SCAN_VERIFY_TIMEOUT_MS` | `3000` | 代理协议握手验证超时（毫秒，500..=30000） |
| `SPEED_TEST_INTERVAL_SECS` | `180` | 首次初始化的节点测速任务默认间隔（秒，3 分钟） |
| `SPEED_TEST_MAX_CONCURRENCY` | `16` | 多目标测速全局最大并发数 |
| `RUST_LOG` | `proxy_scanner_rs=info,tower_http=info` | 日志过滤级别 |

> 说明：`SCAN_POLL_INTERVAL_SECS` / `SPEED_TEST_INTERVAL_SECS` 仅作为首次初始化内置定时任务时的默认间隔；初始化完成后，任务周期以数据库中的 `schedule_tasks` 配置为准，可在界面中随时调整。

### 首次启动自动初始化数据

- 初始管理员账号（`users` 表为空时）。
- 常见代理软件及默认探测端口（Clash、Clash Verge Rev、OpenClash、v2rayN、v2rayA、sing-box、Hiddify、Surge、Shadowsocks 等，以及默认禁用的 Privoxy、Squid、Tor、通用 HTTP 代理）。
- 默认测速网址（cloudflare、huggingface、youtube 默认启用；google、github、cachefly、hetzner、telegram 默认禁用）。
- 内置运行函数与默认定时任务（代理网段扫描任务、代理节点测速任务）。

## 常用命令（Makefile）

运行 `make help` 可查看全部目标与当前镜像配置。

| 命令 | 说明 |
| --- | --- |
| `make dev` | 启动完整后端服务（自动按需构建前端） |
| `make dev-backend` | 仅启动 Rust 后端（跳过前端构建，需已有 `web/build`） |
| `make dev-web` | 启动 SvelteKit 前端开发服务器（热更新） |
| `make web-install` | 按 `bun.lock` 安装前端依赖 |
| `make web-check` | 前端 TypeScript / Svelte 类型检查 |
| `make web-build` | 构建前端静态产物到 `web/build` |
| `make fmt` | 格式化 Rust 代码 |
| `make clippy` | Rust Clippy 静态检查（`-D warnings`） |
| `make test` | 运行 Rust 单元测试 |
| `make check` | 全量检查：前端类型检查 + Clippy + 单元测试 |
| `make build` | 构建发布版单文件二进制 `target/release/pscan` |
| `make docker-build` | 交叉构建镜像并加载到本地 Docker |
| `make docker-export` | 交叉构建并导出 `.tar` 镜像包（便于上传 `docker load`） |
| `make docker-run` | 本地运行容器（挂载 `./data`，自动加载 `.env`） |
| `make docker-stop` | 停止并删除本地容器 |
| `make clean` | 清理 Rust `target` 与前端构建产物 |

## Docker 部署

采用多阶段构建：Bun 构建前端 → Rust 编译单二进制（嵌入前端与迁移）→ Debian 最小运行镜像（非 root 用户，`/app/data` 持久化卷）。

```bash
# 构建并导出镜像包（默认 linux/amd64，可用 PLATFORM=linux/arm64 覆盖）
make docker-export TAG=v0.1.0
# 产物位于 target/docker/proxy-scanner-rs-linux-amd64-v0.1.0.tar

# 上传到服务器后导入运行
docker load -i proxy-scanner-rs-linux-amd64-v0.1.0.tar
docker run -d --name pscan --restart unless-stopped \
  -p 8080:8080 \
  -v /path/to/data:/app/data \
  -e JWT_SECRET=your-strong-random-secret-at-least-32-chars \
  proxy-scanner-rs:v0.1.0
```

镜像内默认配置：`BIND_ADDR=0.0.0.0:8080`、`DATABASE_URL=turso:/app/data/proxy_scanner.db`，内置 `HEALTHCHECK`（执行 `pscan healthcheck`）。

## HTTP API 概览

所有业务接口挂载于 `/api/v1` 下，除公开接口外均需携带 `Authorization: Bearer <token>`。全局按客户端 IP 限流。

### 系统

| 方法 | 路径 | 鉴权 | 说明 |
| --- | --- | --- | --- |
| GET | `/api/v1/health` | 公开 | 健康检查（含数据库连通性） |
| GET | `/api/v1/overview` | 需要 | 节点/网段/测速网址/任务聚合统计 |

### 认证

| 方法 | 路径 | 鉴权 | 说明 |
| --- | --- | --- | --- |
| GET | `/api/v1/auth/config` | 公开 | 获取是否开放公开注册 |
| POST | `/api/v1/auth/login` | 公开 | 登录获取 JWT |
| POST | `/api/v1/auth/register` | 公开（受开关限制） | 注册新账号 |
| GET | `/api/v1/auth/me` | 需要 | 当前用户信息 |
| POST | `/api/v1/auth/password` | 需要 | 修改密码（使旧令牌失效） |

### 代理配置与节点

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET / POST | `/api/v1/proxy-apps` | 代理软件列表 / 新增 |
| PATCH / DELETE | `/api/v1/proxy-apps/{id}` | 更新 / 删除代理软件 |
| GET / POST | `/api/v1/proxy-cidrs` | 扫描网段列表 / 新增 |
| PATCH / DELETE | `/api/v1/proxy-cidrs/{id}` | 更新 / 删除网段 |
| GET / POST | `/api/v1/proxy-urls` | 测速网址列表 / 新增 |
| PATCH / DELETE | `/api/v1/proxy-urls/{id}` | 更新 / 删除测速网址 |
| GET | `/api/v1/proxy-nodes` | 已发现代理节点列表 |
| DELETE | `/api/v1/proxy-nodes/{id}` | 删除节点 |

### 定时任务

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET / POST | `/api/v1/scheduled-tasks` | 任务列表 / 新增 |
| GET / PATCH / DELETE | `/api/v1/scheduled-tasks/{id}` | 查询 / 更新 / 删除任务 |
| POST | `/api/v1/scheduled-tasks/{id}/run` | 手动立即触发任务执行 |
| GET | `/api/v1/scheduled-tasks/runners` | 运行函数列表 |
| GET / PATCH / DELETE | `/api/v1/scheduled-tasks/runners/{id}` | 查询 / 更新 / 删除运行函数 |

## 项目结构

```text
.
├── Cargo.toml / build.rs          # Rust 项目配置；build.rs 在编译期调用 Bun 构建并校验前端产物
├── Makefile                       # 开发、检查、构建与 Docker 快捷命令
├── Dockerfile                     # 三阶段构建（Bun 前端 → Rust 二进制 → Debian 运行镜像）
├── toasty/
│   ├── migrations/                # 数据库迁移 SQL（编译期嵌入并自动执行）
│   ├── snapshots/                 # Toasty schema 快照
│   └── history.toml
├── src/
│   ├── main.rs                    # 入口：配置加载、DB 初始化、后台调度器、优雅停机
│   ├── cli.rs / config.rs         # Clap 参数与环境变量定义、启动期校验
│   ├── db.rs / db/                # 数据库初始化、迁移与启动种子数据
│   ├── router.rs                  # 路由组装、限流、压缩、请求追踪
│   ├── state.rs                   # 全局应用状态（DB、配置、运行中任务锁、调度通知等）
│   ├── models/                    # Toasty 数据模型
│   ├── extractor/                 # JWT 鉴权、校验 JSON、校验 Query 参数提取器
│   ├── error.rs                   # 统一错误响应
│   └── features/
│       ├── auth/                  # 登录、注册、JWT、密码哈希
│       ├── index/                 # 健康检查、总览、静态资源与 SPA 回退
│       ├── proxies/               # 代理软件、网段、网址、节点 CRUD
│       └── schedules/             # 运行函数注册表、定时任务 CRUD、调度器与扫描/测速执行体
└── web/                           # SvelteKit 前端工程（构建产物 web/build 被嵌入二进制）
    ├── src/routes/                # 登录/注册、总览、代理配置、定时任务页面
    ├── src/lib/                   # 组件、HTTP 客户端、hooks 与工具库
    └── static/                    # 静态资源
```

## 开发与测试

```bash
# 前端类型检查
make web-check

# Rust Clippy（-D warnings）与单元测试
make clippy
make test

# 一键全量检查
make check
```

单元测试使用内存数据库（`turso::memory:`），覆盖配置校验、调度器行为、代理协议探测与流式测速等核心逻辑，无需外部依赖。

## 注意事项

- 生产部署请务必设置强随机 `JWT_SECRET`，并修改默认管理员密码。
- 局域网扫描仅应对你拥有或获授权管理的网络使用。
- 首次使用时请在「代理软件」中启用/调整需要探测的端口，在「测速网址」中按网络环境启用合适的测速目标。

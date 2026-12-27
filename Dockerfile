# syntax=docker/dockerfile:1.7

# ==============================================================================
# Stage 1: 使用 Bun 构建 SvelteKit 静态前端产物 (web/build)
# ==============================================================================
FROM oven/bun:1.5.0-slim AS web-builder
WORKDIR /app/web

COPY web/package.json web/bun.lock ./
RUN --mount=type=cache,target=/root/.bun/install/cache \
    bun install --frozen-lockfile

COPY web/ ./
RUN bun run build

# ==============================================================================
# Stage 2: 编译 Rust 发布二进制（嵌入 web/build 静态资源与 Toasty 迁移）
# ==============================================================================
FROM rust:1.101.0-slim-trixie AS rust-builder
WORKDIR /app

RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential \
    ca-certificates \
    clang \
    cmake \
    libclang-dev \
    pkg-config \
    && rm -rf /var/lib/apt/lists/*

# SKIP_WEB_BUILD=1: 跳过 build.rs 调用 Bun，直接复用 Stage 1 产出的 web/build
# FORCE_WEB_BUILD=1: 配合 BuildKit target 缓存挂载，确保每次 web/build 更新都会重新嵌入
ENV SKIP_WEB_BUILD=1 \
    FORCE_WEB_BUILD=1

COPY Cargo.toml Cargo.lock build.rs ./
COPY toasty ./toasty
COPY src ./src
COPY --from=web-builder /app/web/build ./web/build

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp /app/target/release/pscan /usr/local/bin/pscan

# ==============================================================================
# Stage 3: 最小化运行镜像（非 root 用户 + 持久化数据库目录）
# ==============================================================================
FROM debian:trixie-slim AS runtime
WORKDIR /app

RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates \
    tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home --home-dir /app --shell /usr/sbin/nologin appuser \
    && mkdir -p /app/data \
    && chown -R appuser:appuser /app

COPY --from=rust-builder --chmod=0755 /usr/local/bin/pscan /usr/local/bin/pscan

ENV BIND_ADDR=0.0.0.0:8080 \
    DATABASE_URL=turso:/app/data/proxy_scanner.db \
    RUST_LOG=proxy_scanner_rs=info,tower_http=info

VOLUME ["/app/data"]
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --start-interval=5s --retries=3 \
    CMD ["/usr/local/bin/pscan", "healthcheck"]

USER appuser

ENTRYPOINT ["/usr/local/bin/pscan"]

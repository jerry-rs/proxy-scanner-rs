.DEFAULT_GOAL := help

# ==============================================================================
# 可覆盖变量（示例：make docker-export TAG=v0.1.0 或 IMAGE_TAG=v0.1.0）
# 未传 TAG / IMAGE_TAG 时，默认自动生成 "<日期>-<Git短哈希>"（如 20261230-cc1da5e）
# ==============================================================================
IMAGE_NAME     ?= proxy-scanner-rs
DEFAULT_TAG     = $(shell date +%Y%m%d)-$(shell git rev-parse --short HEAD 2>/dev/null || echo nogit)
TAG            ?=
IMAGE_TAG      ?=
RESOLVED_TAG   := $(or $(strip $(TAG)),$(strip $(IMAGE_TAG)),$(DEFAULT_TAG))
IMAGE          := $(IMAGE_NAME):$(RESOLVED_TAG)
IMAGE_SLUG     := $(subst /,-,$(IMAGE_NAME))
PLATFORM       ?= linux/amd64
PLATFORM_SLUG  := $(subst /,-,$(PLATFORM))
TAR_FILE       ?= target/docker/$(IMAGE_SLUG)-$(PLATFORM_SLUG)-$(RESOLVED_TAG).tar

CONTAINER_NAME ?= pscan
PORT           ?= 8080
DATA_DIR       ?= $(CURDIR)/data

.PHONY: help \
	dev dev-backend dev-web web-install web-check web-build \
	fmt clippy test check build \
	docker-build docker-export docker-build-native docker-push docker-run docker-stop \
	clean

help: ## 显示所有可用命令
	@awk 'BEGIN {FS = ":.*##"; printf "\n用法: make <target> [变量=值]\n\n当前配置:\n  IMAGE=$(IMAGE)  PLATFORM=$(PLATFORM)\n  传参方式: TAG=v0.1.0 或 IMAGE_TAG=v0.1.0（不传则自动用 日期-Git短哈希）\n\n可用目标:\n"} \
		/^[a-zA-Z0-9_-]+:.*##/ { printf "  \033[36m%-20s\033[0m %s\n", $$1, $$2 } \
		/^##@/ { printf "\n\033[1m%s\033[0m\n", substr($$0, 5) }' $(MAKEFILE_LIST)

##@ 开发运行
dev: ## 启动完整后端服务（自动按需构建前端）
	cargo run

dev-backend: ## 仅启动 Rust 后端（跳过前端构建，需已有 web/build）
	SKIP_WEB_BUILD=1 cargo run

dev-web: ## 启动 SvelteKit 前端开发服务器（热更新）
	cd web && bun run dev

web-install: ## 安装前端依赖（锁定版本）
	cd web && bun install --frozen-lockfile

##@ 构建与检查
web-check: ## 运行前端 TypeScript / Svelte 类型检查
	cd web && bun run check

web-build: ## 构建前端静态产物（web/build）
	cd web && bun run build

fmt: ## 格式化 Rust 代码
	cargo fmt --all

clippy: ## 运行 Rust Clippy 静态检查（-D warnings）
	@test -d web/build || $(MAKE) web-build
	SKIP_WEB_BUILD=1 cargo clippy --all-targets -- -D warnings

test: ## 运行 Rust 单元测试
	@test -d web/build || $(MAKE) web-build
	SKIP_WEB_BUILD=1 cargo test

check: web-check clippy test ## 全量检查（前端类型检查 + Clippy + 单元测试）

build: ## 构建发布版单文件二进制（target/release/pscan）
	cargo build --release

##@ Docker 构建与部署（默认 linux/amd64，适配 Ubuntu 20.04 x64）
docker-build: ## 交叉构建指定架构镜像并加载到本地 Docker
	docker buildx build --platform $(PLATFORM) -t $(IMAGE) --load .

docker-export: ## 交叉构建并导出 .tar 镜像包（用于上传到 Ubuntu 20.04 执行 docker load）
	@mkdir -p $(dir $(TAR_FILE))
	docker buildx build --platform $(PLATFORM) -t $(IMAGE) -o type=docker,dest=$(TAR_FILE) .
	@echo "导出完成: $(TAR_FILE)"
	@echo "服务器导入: docker load -i $(notdir $(TAR_FILE))"

docker-build-native: ## 在目标服务器本机直接构建镜像（开启 BuildKit）
	DOCKER_BUILDKIT=1 docker build --platform $(PLATFORM) -t $(IMAGE) .

docker-push: ## 交叉构建并推送到镜像仓库（需指定 IMAGE_NAME=<registry>/proxy-scanner-rs）
	docker buildx build --platform $(PLATFORM) -t $(IMAGE) --push .

docker-run: ## 本地运行 Docker 容器（挂载 ./data 并加载 .env）
	@mkdir -p $(DATA_DIR)
	docker run -d --name $(CONTAINER_NAME) --restart unless-stopped \
		-p $(PORT):8080 \
		-v $(DATA_DIR):/app/data \
		$$(test -f .env && echo "--env-file .env") \
		$(IMAGE)

docker-stop: ## 停止并删除本地容器
	docker rm -f $(CONTAINER_NAME)

##@ 清理
clean: ## 清理 Rust target 与前端构建产物
	cargo clean
	rm -rf web/build web/.svelte-kit

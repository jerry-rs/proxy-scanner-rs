<script lang="ts">
	import { Clock, Gauge, Network, Server } from '@lucide/svelte';
	import * as Card from '#lib/components/ui/card/index.js';
	import { overviewApi, RadarScene, type OverviewResponse } from '#lib/features/index/index.js';
	import { useVisibilityPoll } from '#lib/hooks/poll.svelte.js';
	import { toastApiError } from '#lib/http.js';
	import { formatSpeed } from '#lib/utils.js';

	let overview = $state<OverviewResponse | null>(null);

	async function loadOverview(silent = false) {
		try {
			overview = await overviewApi.get();
		} catch (err) {
			if (!silent) toastApiError(err, '加载概览数据失败', '加载概览数据失败');
		}
	}

	$effect(() => {
		void loadOverview();
	});

	useVisibilityPoll(
		() => true,
		() => loadOverview(true),
		5000
	);
</script>

<svelte:head>
	<title>首页</title>
</svelte:head>

<div class="space-y-6">
	<div>
		<h1 class="text-2xl font-semibold tracking-tight">首页</h1>
		<p class="text-muted-foreground text-sm">
			实时掌握局域网代理发现、节点测速与定时调度运行情况
		</p>
	</div>

	<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
		<a href="/proxies/node" class="block transition-opacity hover:opacity-90">
			<Card.Root class="h-full">
				<Card.Content class="gap-1.5">
					<div class="text-muted-foreground flex items-center justify-between text-xs font-medium">
						<span>可用代理节点</span>
						<Server class="size-4" />
					</div>
					<div class="text-2xl font-semibold tabular-nums">
						<span class="text-emerald-600 dark:text-emerald-400">
							{overview?.available_nodes ?? 0}
						</span>
						<span class="text-muted-foreground text-sm font-normal">
							/ {overview?.total_nodes ?? 0}
						</span>
					</div>
					<p class="text-muted-foreground text-xs">
						峰值速度 {(overview?.fastest_speed_kbps ?? 0) > 0
							? formatSpeed(overview!.fastest_speed_kbps)
							: '—'}
					</p>
				</Card.Content>
			</Card.Root>
		</a>

		<a href="/proxies/cidrs" class="block transition-opacity hover:opacity-90">
			<Card.Root class="h-full">
				<Card.Content class="gap-1.5">
					<div class="text-muted-foreground flex items-center justify-between text-xs font-medium">
						<span>代理网段</span>
						<Network class="size-4" />
					</div>
					<div class="text-2xl font-semibold tabular-nums">
						{overview?.enabled_cidrs ?? 0}
						<span class="text-muted-foreground text-sm font-normal">
							/ {overview?.total_cidrs ?? 0}
						</span>
					</div>
					<p class="text-muted-foreground text-xs">已启用自动扫描网段</p>
				</Card.Content>
			</Card.Root>
		</a>

		<a href="/proxies/urls" class="block transition-opacity hover:opacity-90">
			<Card.Root class="h-full">
				<Card.Content class="gap-1.5">
					<div class="text-muted-foreground flex items-center justify-between text-xs font-medium">
						<span>代理网址</span>
						<Gauge class="size-4" />
					</div>
					<div class="text-2xl font-semibold tabular-nums">
						{overview?.enabled_urls ?? 0}
						<span class="text-muted-foreground text-sm font-normal">
							/ {overview?.total_urls ?? 0}
						</span>
					</div>
					<p class="text-muted-foreground text-xs">已启用代理测速网址</p>
				</Card.Content>
			</Card.Root>
		</a>

		<a href="/schedules/tasks" class="block transition-opacity hover:opacity-90">
			<Card.Root class="h-full">
				<Card.Content class="gap-1.5">
					<div class="text-muted-foreground flex items-center justify-between text-xs font-medium">
						<span>调度任务</span>
						<Clock class="size-4" />
					</div>
					<div class="text-2xl font-semibold tabular-nums">
						{overview?.enabled_tasks ?? 0}
						<span class="text-muted-foreground text-sm font-normal">
							/ {overview?.total_tasks ?? 0}
						</span>
					</div>
					<p class="text-muted-foreground text-xs">数据库驱动调度运行中</p>
				</Card.Content>
			</Card.Root>
		</a>
	</div>

	<RadarScene {overview} />
</div>

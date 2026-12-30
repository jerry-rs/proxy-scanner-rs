<script lang="ts">
	import { Check, Copy, Ellipsis, Server, Trash2, Zap } from '@lucide/svelte';
	import { toast } from 'svelte-sonner';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { nodeApi, type ProxyNode, type ProxyProtocol } from '#lib/features/proxies/node/index.js';
	import { urlsApi, type ProxyUrl } from '#lib/features/proxies/urls/index.js';
	import { useVisibilityPoll } from '#lib/hooks/poll.svelte.js';
	import { toastApiError } from '#lib/http.js';
	import { copyText, formatSpeed, formatTimestamp, latencyTone, SELECT_CLASS } from '#lib/utils.js';

	let nodes = $state<ProxyNode[]>([]);
	let proxyUrls = $state<ProxyUrl[]>([]);
	let total = $state(0);
	let loading = $state(false);
	let copiedUrl = $state<string | null>(null);
	let deletingNode = $state<ProxyNode | null>(null);
	let deleting = $state(false);

	let urlIdFilter = $state('');
	let availableFilter = $state<'true' | 'false' | 'all'>('true');
	let protocolFilter = $state<'' | ProxyProtocol>('');
	let limitFilter = $state('10');

	let requestSeq = 0;
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

	const availableCount = $derived(nodes.filter((item) => item.is_available).length);

	const fastestSpeedKbps = $derived.by(() => {
		let best = 0;
		for (const item of nodes) {
			if (item.is_available && item.speed_kbps > best) {
				best = item.speed_kbps;
			}
		}
		return best;
	});

	const lowestLatencyMs = $derived.by(() => {
		let lowest: number | null = null;
		for (const item of nodes) {
			if (item.is_available && item.latency_ms !== null) {
				if (lowest === null || item.latency_ms < lowest) {
					lowest = item.latency_ms;
				}
			}
		}
		return lowest;
	});

	async function loadProxyUrls() {
		try {
			proxyUrls = (await urlsApi.list()).items;
		} catch (err) {
			toastApiError(err, '加载代理网址失败', '加载代理网址失败');
		}
	}

	async function loadNodes(silent = false) {
		const seq = ++requestSeq;
		if (!silent) loading = true;
		try {
			const parsedUrlId = urlIdFilter ? Number.parseInt(urlIdFilter, 10) : undefined;
			const parsedLimit = limitFilter ? Number.parseInt(limitFilter, 10) : undefined;
			const res = await nodeApi.list({
				url_id: parsedUrlId && parsedUrlId > 0 ? parsedUrlId : undefined,
				available: availableFilter,
				protocol: protocolFilter || undefined,
				limit: parsedLimit && parsedLimit > 0 ? parsedLimit : undefined
			});
			if (seq !== requestSeq) return;
			nodes = res.items;
			total = res.total;
		} catch (err) {
			if (seq !== requestSeq) return;
			if (!silent) toastApiError(err, '加载代理节点失败', '加载代理节点失败');
		} finally {
			if (seq === requestSeq) {
				loading = false;
			}
		}
	}

	$effect(() => {
		void loadProxyUrls();
	});

	$effect(() => {
		const _u = urlIdFilter;
		const _a = availableFilter;
		const _p = protocolFilter;
		const _l = limitFilter;
		void [_u, _a, _p, _l];
		void loadNodes();
	});

	useVisibilityPoll(
		() => true,
		() => loadNodes(true),
		5000
	);

	$effect(() => {
		return () => clearTimeout(copyTimer);
	});

	async function copyProxyUrl(url: string) {
		const ok = await copyText(url);
		if (!ok) {
			toast.error('复制失败，请检查浏览器剪贴板权限');
			return;
		}
		copiedUrl = url;
		toast.success(`已复制 ${url}`);
		clearTimeout(copyTimer);
		copyTimer = setTimeout(() => {
			if (copiedUrl === url) copiedUrl = null;
		}, 1800);
	}

	async function handleConfirmDelete() {
		const target = deletingNode;
		if (!target) return;
		deleting = true;
		try {
			await nodeApi.remove(target.id);
			// 递增版本号，丢弃删除前发出的在途静默轮询响应，避免已删行短暂回闪
			requestSeq++;
			nodes = nodes.filter((n) => n.id !== target.id);
			total = Math.max(0, total - 1);
			toast.success(`已删除代理节点 ${target.proxy_url}`);
			deletingNode = null;
		} catch (err) {
			toastApiError(err, '删除代理节点失败');
		} finally {
			deleting = false;
		}
	}
</script>

<svelte:head>
	<title>代理节点</title>
</svelte:head>

<div class="space-y-6">
	<div>
		<h1 class="text-2xl font-semibold tracking-tight">代理节点</h1>
		<p class="text-muted-foreground text-sm">
			按代理网址、可用状态与协议筛选局域网内已发现的代理节点
		</p>
	</div>

	<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
		<Card.Root>
			<Card.Content class="gap-1.5">
				<div class="text-muted-foreground text-xs font-medium">筛选命中节点</div>
				<div class="text-2xl font-semibold tabular-nums">{total}</div>
			</Card.Content>
		</Card.Root>
		<Card.Root>
			<Card.Content class="gap-1.5">
				<div class="text-muted-foreground text-xs font-medium">当前列表可用数</div>
				<div class="text-2xl font-semibold text-emerald-600 tabular-nums dark:text-emerald-400">
					{availableCount}
				</div>
			</Card.Content>
		</Card.Root>
		<Card.Root>
			<Card.Content class="gap-1.5">
				<div class="text-muted-foreground text-xs font-medium">峰值下载速度</div>
				<div class="text-2xl font-semibold tabular-nums">
					{fastestSpeedKbps > 0 ? formatSpeed(fastestSpeedKbps) : '—'}
				</div>
			</Card.Content>
		</Card.Root>
		<Card.Root>
			<Card.Content class="gap-1.5">
				<div class="text-muted-foreground text-xs font-medium">最低首包延迟</div>
				<div class="text-2xl font-semibold tabular-nums">
					{lowestLatencyMs !== null ? `${lowestLatencyMs} ms` : '—'}
				</div>
			</Card.Content>
		</Card.Root>
	</div>

	<Card.Root>
		<Card.Header class="pb-3">
			<Card.Title class="flex items-center gap-2 text-base">
				<Server class="size-4" />
				代理节点列表
			</Card.Title>
			<Card.Description>按测速结果优先展示可用节点，可通过操作菜单一键复制代理地址</Card.Description>
		</Card.Header>
		<Card.Content class="space-y-4">
			<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
				<label class="text-muted-foreground space-y-1.5 text-xs font-medium">
					<span>代理网址</span>
					<select bind:value={urlIdFilter} class={SELECT_CLASS}>
						<option value="">全部网址</option>
						{#each proxyUrls as item (item.id)}
							<option value={String(item.id)}>
								{item.name}{item.enabled ? '' : '（已停用）'}
							</option>
						{/each}
					</select>
				</label>

				<label class="text-muted-foreground space-y-1.5 text-xs font-medium">
					<span>可用状态</span>
					<select bind:value={availableFilter} class={SELECT_CLASS}>
						<option value="all">全部状态</option>
						<option value="true">仅可用</option>
						<option value="false">仅不可用</option>
					</select>
				</label>

				<label class="text-muted-foreground space-y-1.5 text-xs font-medium">
					<span>代理协议</span>
					<select bind:value={protocolFilter} class={SELECT_CLASS}>
						<option value="">全部协议</option>
						<option value="http">HTTP / Mixed</option>
						<option value="socks5">SOCKS5</option>
					</select>
				</label>

				<label class="text-muted-foreground space-y-1.5 text-xs font-medium">
					<span>返回条数</span>
					<select bind:value={limitFilter} class={SELECT_CLASS}>
						<option value="">不限制</option>
						<option value="10">Top 10</option>
						<option value="20">Top 20</option>
						<option value="50">Top 50</option>
					</select>
				</label>
			</div>

			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header class="bg-muted/40 [&_th]:text-muted-foreground [&_th]:text-xs [&_th]:font-medium">
						<Table.Row class="hover:bg-transparent">
							<Table.Head class="w-16 px-4 py-3 text-center">序号</Table.Head>
							<Table.Head class="px-4 py-3">代理 IP</Table.Head>
							<Table.Head class="px-4 py-3">代理地址</Table.Head>
							<Table.Head class="px-4 py-3">代理网址</Table.Head>
							<Table.Head class="px-4 py-3 text-center">协议</Table.Head>
							<Table.Head class="w-24 px-4 py-3 text-center">状态</Table.Head>
							<Table.Head class="px-4 py-3">下载速度</Table.Head>
							<Table.Head class="px-4 py-3 text-center">首包延迟 (TTFB)</Table.Head>
							<Table.Head class="px-4 py-3 whitespace-nowrap">最后检测时间</Table.Head>
							<Table.Head class="px-4 py-3 text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#if loading && nodes.length === 0}
							<Table.Row>
								<Table.Cell colspan={10} class="text-muted-foreground px-4 py-12 text-center">
									正在加载代理节点数据...
								</Table.Cell>
							</Table.Row>
						{:else if nodes.length === 0}
							<Table.Row>
								<Table.Cell colspan={10} class="text-muted-foreground px-4 py-12 text-center">
									暂无符合条件的代理节点，请先前往
									<a href="/proxies/cidrs" class="text-foreground underline underline-offset-4">代理网段</a>
									配置并执行扫描任务
								</Table.Cell>
							</Table.Row>
						{:else}
							{#each nodes as node, index (node.id)}
								<Table.Row class="hover:bg-muted/30">
									<Table.Cell class="text-muted-foreground px-4 py-3 text-center font-mono text-xs tabular-nums">
										{index + 1}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 font-mono text-xs">{node.ip}</Table.Cell>
									<Table.Cell class="px-4 py-3 font-mono text-xs font-medium">{node.proxy_url}</Table.Cell>
									<Table.Cell class="px-4 py-3 whitespace-nowrap">
										{#if node.url_name}
											<Badge variant="outline" class="font-mono text-xs">
												{node.url_name}
											</Badge>
										{:else}
											<span class="text-muted-foreground text-xs">—</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center">
										<span
											class="inline-flex items-center rounded-md border px-2 py-0.5 text-xs font-medium uppercase"
										>
											{node.protocol}
										</span>
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center">
										{#if node.is_available}
											<span
												class="inline-flex items-center rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-xs font-medium text-emerald-600 dark:text-emerald-400"
											>
												可用
											</span>
										{:else}
											<span
												class="bg-destructive/15 text-destructive inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
											>
												不可用
											</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										{#if node.last_checked_at !== null}
											<div class="flex items-center gap-1.5 font-mono text-xs tabular-nums">
												<Zap class="size-3.5 text-amber-500" />
												{node.is_available ? formatSpeed(node.speed_kbps) : '—'}
											</div>
										{:else}
											<span class="text-muted-foreground text-xs">待测速</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center font-mono text-xs tabular-nums">
										<span class={latencyTone(node.latency_ms)}>
											{node.latency_ms !== null ? `${node.latency_ms} ms` : '—'}
										</span>
									</Table.Cell>
									<Table.Cell class="text-muted-foreground px-4 py-3 text-xs whitespace-nowrap tabular-nums">
										{formatTimestamp(node.last_checked_at)}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-right">
										<DropdownMenu.Root>
											<DropdownMenu.Trigger>
												{#snippet child({ props })}
													<Button
														variant="ghost"
														size="icon"
														class="size-8"
														aria-label="打开节点操作菜单"
														{...props}
													>
														<Ellipsis class="size-4" />
													</Button>
												{/snippet}
											</DropdownMenu.Trigger>
											<DropdownMenu.Content align="end" class="w-40">
												<DropdownMenu.Item onSelect={() => void copyProxyUrl(node.proxy_url)}>
													{#if copiedUrl === node.proxy_url}
														<Check class="size-4 text-emerald-600" />
														已复制
													{:else}
														<Copy class="size-4" />
														复制 URL
													{/if}
												</DropdownMenu.Item>
												<DropdownMenu.Separator />
												<DropdownMenu.Item
													variant="destructive"
													onSelect={() => (deletingNode = node)}
												>
													<Trash2 class="size-4" />
													删除节点
												</DropdownMenu.Item>
											</DropdownMenu.Content>
										</DropdownMenu.Root>
									</Table.Cell>
								</Table.Row>
							{/each}
						{/if}
					</Table.Body>
				</Table.Root>
			</div>
		</Card.Content>
	</Card.Root>
</div>

<AlertDialog.Root
	open={deletingNode !== null}
	onOpenChange={(open) => {
		if (!open && !deleting) deletingNode = null;
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>确认删除代理节点</AlertDialog.Title>
			<AlertDialog.Description>
				确定要删除代理节点
				<span class="text-foreground font-mono font-medium">{deletingNode?.proxy_url}</span>
				吗？此操作不可恢复。
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel disabled={deleting}>取消</AlertDialog.Cancel>
			<AlertDialog.Action
				variant="destructive"
				onclick={() => void handleConfirmDelete()}
				disabled={deleting}
			>
				{deleting ? '删除中...' : '确认删除'}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<script lang="ts">
	import { Ellipsis, Gauge, Pause, Pencil, Play, Plus, RefreshCw, Trash2 } from '@lucide/svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { toast } from 'svelte-sonner';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as HoverCard from '#lib/components/ui/hover-card/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { urlsApi, type ProxyUrl } from '#lib/features/proxies/urls/index.js';
	import { toastApiError } from '#lib/http.js';

	let proxyUrls = $state<ProxyUrl[]>([]);
	let loading = $state(false);
	const busyIds = new SvelteSet<number>();

	let formOpen = $state(false);
	let editingUrl = $state<ProxyUrl | null>(null);
	let form = $state({
		name: '',
		description: '',
		url: '',
		range: '0-2097151',
		timeout: '10',
		enabled: true
	});
	let saving = $state(false);

	let deletingUrl = $state<ProxyUrl | null>(null);
	let deleting = $state(false);

	async function loadProxyUrls() {
		loading = true;
		try {
			proxyUrls = (await urlsApi.list()).items;
		} catch (err) {
			toastApiError(err, '加载代理网址失败', '加载代理网址失败');
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void loadProxyUrls();
	});

	function openDialog(item: ProxyUrl | null = null) {
		editingUrl = item;
		form = item
			? {
					name: item.name,
					description: item.description,
					url: item.url,
					range: item.range_bytes ?? '',
					timeout: String(item.timeout_secs),
					enabled: item.enabled
				}
			: {
					name: '',
					description: '',
					url: '',
					range: '0-2097151',
					timeout: '10',
					enabled: true
				};
		formOpen = true;
	}

	async function handleSave(event: SubmitEvent) {
		event.preventDefault();
		const name = form.name.trim();
		const description = form.description.trim();
		const url = form.url.trim();
		const rangeBytes = form.range.trim() || null;
		const timeoutRaw = form.timeout.trim();
		const timeoutSecs = /^\d+$/.test(timeoutRaw) ? Number.parseInt(timeoutRaw, 10) : 0;

		if (!name) {
			toast.error('请填写代理网址唯一标识');
			return;
		}
		if (!url.startsWith('http://') && !url.startsWith('https://')) {
			toast.error('测速 URL 必须以 http:// 或 https:// 开头');
			return;
		}
		if (timeoutSecs < 1 || timeoutSecs > 300) {
			toast.error('超时时间必须是 1 到 300 之间的整数（秒）');
			return;
		}

		const payload = {
			name,
			description,
			url,
			range_bytes: rangeBytes,
			timeout_secs: timeoutSecs,
			enabled: form.enabled
		};
		saving = true;
		try {
			if (editingUrl) {
				const updated = await urlsApi.update(editingUrl.id, payload);
				proxyUrls = proxyUrls.map((item) => (item.id === updated.id ? updated : item));
				toast.success('代理网址已更新');
			} else {
				const created = await urlsApi.create(payload);
				proxyUrls = [...proxyUrls, created];
				toast.success('代理网址已创建');
			}
			formOpen = false;
		} catch (err) {
			toastApiError(err, '保存代理网址失败');
		} finally {
			saving = false;
		}
	}

	async function handleToggleEnabled(item: ProxyUrl) {
		busyIds.add(item.id);
		try {
			const updated = await urlsApi.update(item.id, { enabled: !item.enabled });
			proxyUrls = proxyUrls.map((u) => (u.id === updated.id ? updated : u));
			toast.success(updated.enabled ? `已启用 ${item.name}` : `已停用 ${item.name}`);
		} catch (err) {
			toastApiError(err, '切换启停状态失败');
			void loadProxyUrls();
		} finally {
			busyIds.delete(item.id);
		}
	}

	async function handleConfirmDelete() {
		const target = deletingUrl;
		if (!target) return;
		deleting = true;
		try {
			await urlsApi.remove(target.id);
			proxyUrls = proxyUrls.filter((item) => item.id !== target.id);
			toast.success(`已删除代理网址 ${target.name}`);
			deletingUrl = null;
		} catch (err) {
			toastApiError(err, '删除代理网址失败');
		} finally {
			deleting = false;
		}
	}
</script>

<svelte:head>
	<title>代理网址</title>
</svelte:head>

<div class="space-y-6">
	<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
		<div>
			<h1 class="text-2xl font-semibold tracking-tight">代理网址</h1>
			<p class="text-muted-foreground text-sm">
				配置代理测速下载 URL 与可选 HTTP Range 分段范围，在保证测速准确的同时减少流量消耗
			</p>
		</div>
		<div class="flex items-center gap-2">
			<Button variant="outline" size="sm" onclick={() => void loadProxyUrls()} disabled={loading}>
				<RefreshCw class={loading ? 'size-4 animate-spin' : 'size-4'} />
				刷新
			</Button>
			<Button size="sm" onclick={() => openDialog()}>
				<Plus class="size-4" />
				新增网址
			</Button>
		</div>
	</div>

	<Card.Root>
		<Card.Header class="pb-3">
			<Card.Title class="flex items-center gap-2 text-base">
				<Gauge class="size-4" />
				代理网址列表
			</Card.Title>
			<Card.Description>启用的代理网址会在测速任务执行时参与评估，自动聚合节点最佳下载速度与最低首包延迟</Card.Description>
		</Card.Header>
		<Card.Content>
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header class="bg-muted/40 [&_th]:text-muted-foreground [&_th]:text-xs [&_th]:font-medium">
						<Table.Row class="hover:bg-transparent">
							<Table.Head class="w-16 px-4 py-3 text-center">序号</Table.Head>
							<Table.Head class="px-4 py-3">名称</Table.Head>
							<Table.Head class="px-4 py-3">用途说明</Table.Head>
							<Table.Head class="px-4 py-3">测速 URL</Table.Head>
							<Table.Head class="px-4 py-3 whitespace-nowrap">HTTP Range</Table.Head>
							<Table.Head class="px-4 py-3 whitespace-nowrap">超时时间</Table.Head>
							<Table.Head class="w-24 px-4 py-3 text-center whitespace-nowrap">状态</Table.Head>
							<Table.Head class="px-4 py-3 text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#if loading && proxyUrls.length === 0}
							<Table.Row>
								<Table.Cell colspan={8} class="text-muted-foreground px-4 py-12 text-center">
									正在加载代理网址配置...
								</Table.Cell>
							</Table.Row>
						{:else if proxyUrls.length === 0}
							<Table.Row>
								<Table.Cell colspan={8} class="text-muted-foreground px-4 py-12 text-center">
									暂无代理网址，点击右上角「新增网址」添加
								</Table.Cell>
							</Table.Row>
						{:else}
							{#each proxyUrls as item, index (item.id)}
								<Table.Row class="hover:bg-muted/30">
									<Table.Cell class="text-muted-foreground px-4 py-3 text-center font-mono text-xs tabular-nums">
										{index + 1}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 font-mono text-sm font-medium">{item.name}</Table.Cell>
									<Table.Cell class="text-muted-foreground max-w-xs px-4 py-3 text-xs whitespace-normal">
										{item.description || '—'}
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										<HoverCard.Root openDelay={200} closeDelay={100}>
											<HoverCard.Trigger>
												{#snippet child({ props })}
													<div
														{...props}
														class="text-muted-foreground hover:text-foreground block max-w-[240px] cursor-default truncate font-mono text-xs transition-colors sm:max-w-[300px]"
													>
														{item.url}
													</div>
												{/snippet}
											</HoverCard.Trigger>
											<HoverCard.Content
												align="start"
												class="w-96 max-w-[calc(100vw-2rem)] space-y-2"
											>
												<p class="font-mono text-xs break-all select-all">{item.url}</p>
											</HoverCard.Content>
										</HoverCard.Root>
									</Table.Cell>
									<Table.Cell class="px-4 py-3 whitespace-nowrap">
										{#if item.range_bytes}
											<Badge
												variant="outline"
												class="border-emerald-500/30 bg-emerald-500/15 font-mono text-emerald-600 dark:text-emerald-400"
											>
												bytes={item.range_bytes}
											</Badge>
										{:else}
											<Badge
												variant="outline"
												class="text-muted-foreground border-border bg-muted/30 font-mono"
											>
												bytes=0-
											</Badge>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-sm tabular-nums whitespace-nowrap">
										{item.timeout_secs} 秒
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center whitespace-nowrap">
										{#if item.enabled}
											<span
												class="inline-flex items-center rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-xs font-medium text-emerald-600 dark:text-emerald-400"
											>
												已启用
											</span>
										{:else}
											<span
												class="bg-muted text-muted-foreground inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
											>
												已停用
											</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-right">
										<DropdownMenu.Root>
											<DropdownMenu.Trigger>
												{#snippet child({ props })}
													<Button
														variant="ghost"
														size="icon"
														class="size-8"
														aria-label="打开操作菜单"
														{...props}
													>
														<Ellipsis class="size-4" />
													</Button>
												{/snippet}
											</DropdownMenu.Trigger>
											<DropdownMenu.Content align="end" class="w-40">
												<DropdownMenu.Item
													disabled={busyIds.has(item.id)}
													onSelect={() => void handleToggleEnabled(item)}
												>
													{#if item.enabled}
														<Pause class="size-4" />
														停用
													{:else}
														<Play class="size-4" />
														启用
													{/if}
												</DropdownMenu.Item>
												<DropdownMenu.Item onSelect={() => openDialog(item)}>
													<Pencil class="size-4" />
													编辑
												</DropdownMenu.Item>
												<DropdownMenu.Separator />
												<DropdownMenu.Item
													variant="destructive"
													onSelect={() => (deletingUrl = item)}
												>
													<Trash2 class="size-4" />
													删除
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

<Dialog.Root bind:open={formOpen}>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editingUrl ? '编辑代理网址' : '新增代理网址'}</Dialog.Title>
			<Dialog.Description>
				测速引擎将使用流式零拷贝方式测算节点下载速度与首包延迟（TTFB）。
			</Dialog.Description>
		</Dialog.Header>

		<form onsubmit={handleSave} class="grid gap-4">
			<Field.Group>
				<Field.Field>
					<Field.Label for="proxy-url-name">唯一标识（name）</Field.Label>
					<Input
						id="proxy-url-name"
						maxlength={64}
						placeholder="例如 github / huggingface / cloudflare"
						bind:value={form.name}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="proxy-url-desc">用途说明（可选）</Field.Label>
					<Input
						id="proxy-url-desc"
						maxlength={255}
						placeholder="例如 Cloudflare 官方带宽测速（2MB）"
						bind:value={form.description}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="proxy-url-value">测速下载 URL（url）</Field.Label>
					<Input
						id="proxy-url-value"
						placeholder="https://..."
						bind:value={form.url}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="proxy-url-range">HTTP Range 范围（可选）</Field.Label>
					<Input
						id="proxy-url-range"
						placeholder="例如 0-2097151（留空不限制）"
						bind:value={form.range}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="proxy-url-timeout">超时时间（秒，1-300）</Field.Label>
					<Input
						id="proxy-url-timeout"
						type="number"
						min="1"
						max="300"
						bind:value={form.timeout}
						disabled={saving}
					/>
				</Field.Field>

				<label class="flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm">
					<div>
						<div class="font-medium">启用该代理网址</div>
						<div class="text-muted-foreground text-xs">停用后后台测速任务将不再请求此网址</div>
					</div>
					<input
						type="checkbox"
						class="border-input accent-primary size-4 rounded"
						bind:checked={form.enabled}
						disabled={saving}
					/>
				</label>
			</Field.Group>

			<Dialog.Footer class="pt-2">
				<Button type="button" variant="outline" onclick={() => (formOpen = false)} disabled={saving}>
					取消
				</Button>
				<Button type="submit" disabled={saving}>{saving ? '保存中...' : '保存'}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root
	open={deletingUrl !== null}
	onOpenChange={(open) => {
		if (!open && !deleting) deletingUrl = null;
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>确认删除代理网址</AlertDialog.Title>
			<AlertDialog.Description>
				确定要删除代理网址 <span class="text-foreground font-mono font-medium">{deletingUrl?.name}</span> 吗？此操作不可恢复。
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

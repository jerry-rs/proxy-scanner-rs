<script lang="ts">
	import { Ellipsis, Network, Pause, Pencil, Play, Plus, RefreshCw, Trash2 } from '@lucide/svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { toast } from 'svelte-sonner';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { cidrsApi, type ProxyCidr } from '#lib/features/proxies/cidrs/index.js';
	import { useVisibilityPoll } from '#lib/hooks/poll.svelte.js';
	import { toastApiError } from '#lib/http.js';
	import { formatDurationSecs, formatTimestamp } from '#lib/utils.js';

	let cidrs = $state<ProxyCidr[]>([]);
	let loading = $state(false);
	const busyIds = new SvelteSet<number>();

	let formOpen = $state(false);
	let editingCidr = $state<ProxyCidr | null>(null);
	let form = $state({
		cidr: '192.168.1.0/24',
		delay: '600',
		enabled: true
	});
	let saving = $state(false);

	let deletingCidr = $state<ProxyCidr | null>(null);
	let deleting = $state(false);

	const hasScanningCidrs = $derived(cidrs.some((c) => c.is_scanning));

	async function loadData(silent = false) {
		if (!silent) loading = true;
		try {
			cidrs = (await cidrsApi.list()).items;
		} catch (err) {
			if (!silent) toastApiError(err, '加载代理网段失败', '加载代理网段失败');
		} finally {
			if (!silent) loading = false;
		}
	}

	$effect(() => {
		void loadData();
	});

	useVisibilityPoll(
		() => hasScanningCidrs,
		() => loadData(true),
		4000
	);

	function openDialog(item: ProxyCidr | null = null) {
		editingCidr = item;
		form = item
			? {
					cidr: item.cidr,
					delay: String(item.rescan_delay_secs),
					enabled: item.enabled
				}
			: {
					cidr: '192.168.1.0/24',
					delay: '600',
					enabled: true
				};
		formOpen = true;
	}

	async function handleSave(event: SubmitEvent) {
		event.preventDefault();
		const cidr = form.cidr.trim();
		const delayRaw = form.delay.trim();
		const delay = /^\d+$/.test(delayRaw) ? Number.parseInt(delayRaw, 10) : 0;

		if (!cidr) {
			toast.error('请填写 CIDR 网段');
			return;
		}
		if (delay <= 0) {
			toast.error('冷却时间必须是大于 0 的整数（秒）');
			return;
		}

		const payload = { cidr, rescan_delay_secs: delay, enabled: form.enabled };
		saving = true;
		try {
			if (editingCidr) {
				const updated = await cidrsApi.update(editingCidr.id, payload);
				cidrs = cidrs.map((c) => (c.id === updated.id ? updated : c));
				toast.success('代理网段已更新');
			} else {
				const created = await cidrsApi.create(payload);
				cidrs = [...cidrs, created];
				toast.success('代理网段已创建');
			}
			formOpen = false;
		} catch (err) {
			toastApiError(err, '保存代理网段失败');
		} finally {
			saving = false;
		}
	}

	async function handleToggleEnabled(item: ProxyCidr) {
		busyIds.add(item.id);
		try {
			const updated = await cidrsApi.update(item.id, { enabled: !item.enabled });
			cidrs = cidrs.map((c) => (c.id === updated.id ? updated : c));
			toast.success(updated.enabled ? `已启用 ${item.cidr}` : `已停用 ${item.cidr}`);
		} catch (err) {
			toastApiError(err, '切换启停状态失败');
			void loadData(true);
		} finally {
			busyIds.delete(item.id);
		}
	}

	async function handleConfirmDelete() {
		const target = deletingCidr;
		if (!target) return;
		deleting = true;
		try {
			await cidrsApi.remove(target.id);
			cidrs = cidrs.filter((c) => c.id !== target.id);
			toast.success(`已删除网段 ${target.cidr}`);
			deletingCidr = null;
		} catch (err) {
			toastApiError(err, '删除代理网段失败');
		} finally {
			deleting = false;
		}
	}
</script>

<svelte:head>
	<title>代理网段</title>
</svelte:head>

<div class="space-y-6">
	<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
		<div>
			<h1 class="text-2xl font-semibold tracking-tight">代理网段</h1>
			<p class="text-muted-foreground text-sm">
				配置局域网 CIDR 网段与扫描冷却周期，探测端口自动汇总自已启用的代理软件
			</p>
		</div>
		<div class="flex items-center gap-2">
			<Button variant="outline" size="sm" onclick={() => void loadData()} disabled={loading}>
				<RefreshCw class={loading ? 'size-4 animate-spin' : 'size-4'} />
				刷新
			</Button>
			<Button size="sm" onclick={() => openDialog()}>
				<Plus class="size-4" />
				新增网段
			</Button>
		</div>
	</div>

	<Card.Root>
		<Card.Header class="pb-3">
			<Card.Title class="flex items-center gap-2 text-base">
				<Network class="size-4" />
				CIDR 网段列表
			</Card.Title>
			<Card.Description>支持 IPv4（/8 及以上）和 IPv6（/112 及以上）大网段的并发扫描</Card.Description>
		</Card.Header>
		<Card.Content>
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header class="bg-muted/40 [&_th]:text-muted-foreground [&_th]:text-xs [&_th]:font-medium">
						<Table.Row class="hover:bg-transparent">
							<Table.Head class="w-16 px-4 py-3 text-center">序号</Table.Head>
							<Table.Head class="px-4 py-3">CIDR 网段</Table.Head>
							<Table.Head class="px-4 py-3 text-center whitespace-nowrap">冷却周期</Table.Head>
							<Table.Head class="px-4 py-3 whitespace-nowrap">上次完成时间</Table.Head>
							<Table.Head class="w-24 px-4 py-3 text-center whitespace-nowrap">状态</Table.Head>
							<Table.Head class="px-4 py-3 text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#if loading && cidrs.length === 0}
							<Table.Row>
								<Table.Cell colspan={6} class="text-muted-foreground px-4 py-12 text-center">
									正在加载代理网段...
								</Table.Cell>
							</Table.Row>
						{:else if cidrs.length === 0}
							<Table.Row>
								<Table.Cell colspan={6} class="text-muted-foreground px-4 py-12 text-center">
									暂无代理网段，点击右上角「新增网段」开始局域网自动扫描
								</Table.Cell>
							</Table.Row>
						{:else}
							{#each cidrs as item, index (item.id)}
								<Table.Row class="hover:bg-muted/30">
									<Table.Cell class="text-muted-foreground px-4 py-3 text-center font-mono text-xs tabular-nums">
										{index + 1}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 font-mono text-sm font-medium">{item.cidr}</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center text-sm tabular-nums whitespace-nowrap">
										<span class="text-muted-foreground text-xs">{formatDurationSecs(item.rescan_delay_secs)}</span>
									</Table.Cell>
									<Table.Cell class="text-muted-foreground px-4 py-3 text-xs whitespace-nowrap tabular-nums">
										{item.last_completed_at ? formatTimestamp(item.last_completed_at) : '尚未完成'}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center whitespace-nowrap">
										{#if item.is_scanning}
											<span
												class="inline-flex items-center rounded-full bg-amber-500/15 px-2.5 py-0.5 text-xs font-medium text-amber-700 dark:text-amber-300"
											>
												扫描中
											</span>
										{:else if item.enabled}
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
														aria-label="打开网段操作菜单"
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
													onSelect={() => (deletingCidr = item)}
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
			<Dialog.Title>{editingCidr ? '编辑代理网段' : '新增代理网段'}</Dialog.Title>
			<Dialog.Description>
				支持 IPv4（如 192.168.1.0/24、10.0.0.0/16）及 /112 以上的 IPv6 网段。
			</Dialog.Description>
		</Dialog.Header>

		<form onsubmit={handleSave} class="grid gap-4">
			<Field.Group>
				<Field.Field>
					<Field.Label for="proxy-cidr">CIDR 网段</Field.Label>
					<Input
						id="proxy-cidr"
						placeholder="例如 192.168.1.0/24"
						bind:value={form.cidr}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="proxy-cidr-delay">扫描完成冷却等待时间（秒）</Field.Label>
					<Input
						id="proxy-cidr-delay"
						type="number"
						min="1"
						placeholder="例如 /24 设 600"
						bind:value={form.delay}
						disabled={saving}
					/>
				</Field.Field>

				<label class="flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm">
					<div>
						<div class="font-medium">启用自动调度</div>
						<div class="text-muted-foreground text-xs">关闭后网段扫描任务将跳过该网段</div>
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
	open={deletingCidr !== null}
	onOpenChange={(open) => {
		if (!open && !deleting) deletingCidr = null;
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>确认删除代理网段</AlertDialog.Title>
			<AlertDialog.Description>
				确定要删除网段 <span class="text-foreground font-mono font-medium">{deletingCidr?.cidr}</span> 吗？已发现的代理节点不会被删除。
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

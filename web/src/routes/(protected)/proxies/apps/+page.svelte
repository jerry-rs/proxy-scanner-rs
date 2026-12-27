<script lang="ts">
	import { Boxes, Ellipsis, Pause, Pencil, Play, Plus, RefreshCw, Trash2 } from '@lucide/svelte';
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
	import { appsApi, type ProxyApp } from '#lib/features/proxies/apps/index.js';
	import { toastApiError } from '#lib/http.js';

	let apps = $state<ProxyApp[]>([]);
	let loading = $state(false);
	const busyIds = new SvelteSet<number>();

	let formOpen = $state(false);
	let editingApp = $state<ProxyApp | null>(null);
	let form = $state({
		name: '',
		description: '',
		ports: '7890, 7891',
		enabled: true
	});
	let saving = $state(false);

	let deletingApp = $state<ProxyApp | null>(null);
	let deleting = $state(false);

	async function loadApps() {
		loading = true;
		try {
			apps = (await appsApi.list()).items;
		} catch (err) {
			toastApiError(err, '加载代理软件配置失败', '加载代理软件配置失败');
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void loadApps();
	});

	function parsePorts(raw: string): number[] | null {
		const parts = raw
			.split(/[\s,，]+/)
			.map((s) => s.trim())
			.filter(Boolean);
		if (parts.length === 0) return null;

		const parsed: number[] = [];
		for (const item of parts) {
			if (!/^\d+$/.test(item)) return null;
			const port = Number.parseInt(item, 10);
			if (port < 1 || port > 65535) return null;
			parsed.push(port);
		}
		return Array.from(new Set(parsed)).sort((a, b) => a - b);
	}

	function openDialog(app: ProxyApp | null = null) {
		editingApp = app;
		form = app
			? {
					name: app.name,
					description: app.description,
					ports: app.ports.join(', '),
					enabled: app.enabled
				}
			: {
					name: '',
					description: '',
					ports: '7890, 7891',
					enabled: true
				};
		formOpen = true;
	}

	async function handleSave(event: SubmitEvent) {
		event.preventDefault();
		const name = form.name.trim();
		const description = form.description.trim();
		const ports = parsePorts(form.ports);

		if (!name) {
			toast.error('请填写代理软件名称');
			return;
		}
		if (!ports) {
			toast.error('端口列表格式无效，请输入逗号分隔的 1-65535 端口号');
			return;
		}

		const payload = { name, description, ports, enabled: form.enabled };
		saving = true;
		try {
			if (editingApp) {
				const updated = await appsApi.update(editingApp.id, payload);
				apps = apps.map((item) => (item.id === updated.id ? updated : item));
				toast.success(`已更新代理软件 ${updated.name}`);
			} else {
				const created = await appsApi.create(payload);
				apps = [...apps, created];
				toast.success(`已添加代理软件 ${created.name}`);
			}
			formOpen = false;
		} catch (err) {
			toastApiError(err, '保存代理软件失败');
		} finally {
			saving = false;
		}
	}

	async function handleToggle(app: ProxyApp) {
		busyIds.add(app.id);
		try {
			const updated = await appsApi.update(app.id, { enabled: !app.enabled });
			apps = apps.map((item) => (item.id === updated.id ? updated : item));
			toast.success(updated.enabled ? `已启用 ${updated.name}` : `已停用 ${updated.name}`);
		} catch (err) {
			toastApiError(err, '切换启停状态失败');
			void loadApps();
		} finally {
			busyIds.delete(app.id);
		}
	}

	async function handleConfirmDelete() {
		const target = deletingApp;
		if (!target) return;
		deleting = true;
		try {
			await appsApi.remove(target.id);
			apps = apps.filter((item) => item.id !== target.id);
			toast.success(`已删除代理软件 ${target.name}`);
			deletingApp = null;
		} catch (err) {
			toastApiError(err, '删除代理软件失败');
		} finally {
			deleting = false;
		}
	}
</script>

<svelte:head>
	<title>代理软件</title>
</svelte:head>

<div class="space-y-6">
	<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
		<div>
			<h1 class="text-2xl font-semibold tracking-tight">代理软件</h1>
			<p class="text-muted-foreground text-sm">
				集中管理各类代理软件的监听端口，网段扫描时自动去重合并已启用软件的端口
			</p>
		</div>
		<div class="flex items-center gap-2">
			<Button variant="outline" size="sm" onclick={() => void loadApps()} disabled={loading}>
				<RefreshCw class={loading ? 'size-4 animate-spin' : 'size-4'} />
				刷新
			</Button>
			<Button size="sm" onclick={() => openDialog()}>
				<Plus class="size-4" />
				新增代理软件
			</Button>
		</div>
	</div>

	<Card.Root>
		<Card.Header class="pb-3">
			<Card.Title class="flex items-center gap-2 text-base">
				<Boxes class="size-4" />
				代理软件清单
			</Card.Title>
			<Card.Description>新增、编辑或启停软件端口后，将在下一次网段扫描时自动生效</Card.Description>
		</Card.Header>
		<Card.Content>
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header class="bg-muted/40 [&_th]:text-muted-foreground [&_th]:text-xs [&_th]:font-medium">
						<Table.Row class="hover:bg-transparent">
							<Table.Head class="w-16 px-4 py-3 text-center">序号</Table.Head>
							<Table.Head class="px-4 py-3">软件名称</Table.Head>
							<Table.Head class="px-4 py-3">说明</Table.Head>
							<Table.Head class="px-4 py-3">探测端口</Table.Head>
							<Table.Head class="w-24 px-4 py-3 text-center whitespace-nowrap">状态</Table.Head>
							<Table.Head class="px-4 py-3 text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#if loading && apps.length === 0}
							<Table.Row>
								<Table.Cell colspan={6} class="text-muted-foreground px-4 py-12 text-center">
									正在加载代理软件配置...
								</Table.Cell>
							</Table.Row>
						{:else if apps.length === 0}
							<Table.Row>
								<Table.Cell colspan={6} class="text-muted-foreground px-4 py-12 text-center">
									暂无代理软件配置，点击右上角「新增代理软件」添加
								</Table.Cell>
							</Table.Row>
						{:else}
							{#each apps as app, index (app.id)}
								<Table.Row class="hover:bg-muted/30">
									<Table.Cell class="text-muted-foreground px-4 py-3 text-center font-mono text-xs tabular-nums">
										{index + 1}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 font-medium">{app.name}</Table.Cell>
									<Table.Cell class="text-muted-foreground max-w-md px-4 py-3 text-xs whitespace-normal">
										{app.description || '—'}
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										<div class="flex flex-wrap gap-1">
											{#each app.ports as port (port)}
												<span
													class="bg-secondary text-secondary-foreground inline-flex items-center rounded-md px-2 py-0.5 font-mono text-xs"
												>
													{port}
												</span>
											{/each}
										</div>
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center whitespace-nowrap">
										{#if app.enabled}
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
														aria-label="打开代理软件操作菜单"
														{...props}
													>
														<Ellipsis class="size-4" />
													</Button>
												{/snippet}
											</DropdownMenu.Trigger>
											<DropdownMenu.Content align="end" class="w-40">
												<DropdownMenu.Item
													disabled={busyIds.has(app.id)}
													onSelect={() => void handleToggle(app)}
												>
													{#if app.enabled}
														<Pause class="size-4" />
														停用
													{:else}
														<Play class="size-4" />
														启用
													{/if}
												</DropdownMenu.Item>
												<DropdownMenu.Item onSelect={() => openDialog(app)}>
													<Pencil class="size-4" />
													编辑
												</DropdownMenu.Item>
												<DropdownMenu.Separator />
												<DropdownMenu.Item
													variant="destructive"
													onSelect={() => (deletingApp = app)}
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
			<Dialog.Title>{editingApp ? '编辑代理软件' : '新增代理软件'}</Dialog.Title>
			<Dialog.Description>
				维护代理软件的常见监听端口，启用后所有网段扫描都会自动探测这些端口。
			</Dialog.Description>
		</Dialog.Header>

		<form onsubmit={handleSave} class="grid gap-4">
			<Field.Group>
				<Field.Field>
					<Field.Label for="app-name">软件名称</Field.Label>
					<Input
						id="app-name"
						maxlength={64}
						placeholder="例如 Clash / v2rayN / sing-box"
						bind:value={form.name}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="app-desc">说明（可选）</Field.Label>
					<Input
						id="app-desc"
						maxlength={255}
						placeholder="例如 常见混合端口与 SOCKS5 端口"
						bind:value={form.description}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="app-ports">监听端口列表（逗号分隔）</Field.Label>
					<Input
						id="app-ports"
						placeholder="例如 7890, 7891, 7892"
						bind:value={form.ports}
						disabled={saving}
					/>
				</Field.Field>

				<label class="flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm">
					<div>
						<div class="font-medium">参与网段扫描</div>
						<div class="text-muted-foreground text-xs">关闭后扫描器将不再探测该软件的端口</div>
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
				<Button type="submit" disabled={saving}>{saving ? '保存中...' : '保存配置'}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root
	open={deletingApp !== null}
	onOpenChange={(open) => {
		if (!open && !deleting) deletingApp = null;
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>确认删除代理软件</AlertDialog.Title>
			<AlertDialog.Description>
				确定要删除代理软件 <span class="text-foreground font-medium">{deletingApp?.name}</span> 吗？已发现的代理节点不会被删除。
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

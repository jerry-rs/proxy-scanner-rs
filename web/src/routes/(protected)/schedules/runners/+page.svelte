<script lang="ts">
	import { Ellipsis, Pause, Pencil, Play, RefreshCw, Trash2 } from '@lucide/svelte';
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
	import { schedulesApi, type ScheduleRunner } from '#lib/features/schedules/index.js';
	import { toastApiError } from '#lib/http.js';
	import { formatTimestamp } from '#lib/utils.js';

	let runners = $state<ScheduleRunner[]>([]);
	let loading = $state(false);
	const busyIds = new SvelteSet<number>();

	let formOpen = $state(false);
	let editingRunner = $state<ScheduleRunner | null>(null);
	let form = $state({
		name: '',
		description: '',
		enabled: true
	});
	let saving = $state(false);

	let deletingRunner = $state<ScheduleRunner | null>(null);
	let deleting = $state(false);

	async function loadRunners() {
		loading = true;
		try {
			runners = await schedulesApi.listRunners();
		} catch (err) {
			toastApiError(err, '加载运行函数失败', '加载运行函数失败');
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void loadRunners();
	});

	function openEditDialog(runner: ScheduleRunner) {
		editingRunner = runner;
		form = {
			name: runner.name,
			description: runner.description,
			enabled: runner.enabled
		};
		formOpen = true;
	}

	async function handleSave(event: SubmitEvent) {
		event.preventDefault();
		if (!editingRunner) return;

		const name = form.name.trim();
		const description = form.description.trim();
		if (!name) {
			toast.error('请填写运行函数名称');
			return;
		}

		saving = true;
		try {
			const updated = await schedulesApi.updateRunner(editingRunner.id, {
				name,
				description,
				enabled: form.enabled
			});
			runners = runners.map((item) => (item.id === updated.id ? updated : item));
			toast.success(`已更新运行函数「${updated.name}」`);
			formOpen = false;
		} catch (err) {
			toastApiError(err, '保存运行函数配置失败');
		} finally {
			saving = false;
		}
	}

	async function handleToggle(runner: ScheduleRunner) {
		busyIds.add(runner.id);
		try {
			const updated = await schedulesApi.updateRunner(runner.id, {
				enabled: !runner.enabled
			});
			runners = runners.map((item) => (item.id === updated.id ? updated : item));
			toast.success(
				updated.enabled
					? `已启用运行函数「${updated.name}」`
					: `已禁用运行函数「${updated.name}」`
			);
		} catch (err) {
			toastApiError(err, '切换启停失败');
		} finally {
			busyIds.delete(runner.id);
		}
	}

	async function handleConfirmDelete() {
		const target = deletingRunner;
		if (!target) return;
		deleting = true;
		try {
			await schedulesApi.removeRunner(target.id);
			runners = runners.filter((item) => item.id !== target.id);
			toast.success(`已删除运行函数「${target.name}」`);
			deletingRunner = null;
		} catch (err) {
			toastApiError(err, '删除运行函数失败');
		} finally {
			deleting = false;
		}
	}
</script>

<svelte:head>
	<title>运行函数</title>
</svelte:head>

<div class="space-y-6">
	<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
		<div>
			<h1 class="text-2xl font-semibold tracking-tight">运行函数</h1>
			<p class="text-muted-foreground text-sm">
				统一管理可供调度任务绑定的后端运行函数，禁用后所有关联任务将暂停调度与手动触发
			</p>
		</div>
		<div class="flex items-center gap-2">
			<Button variant="outline" size="sm" onclick={() => void loadRunners()} disabled={loading}>
				<RefreshCw class={loading ? 'size-4 animate-spin' : 'size-4'} />
				刷新
			</Button>
		</div>
	</div>

	<Card.Root>
		<Card.Content>
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header
						class="bg-muted/40 [&_th]:text-muted-foreground [&_th]:text-xs [&_th]:font-medium"
					>
						<Table.Row class="hover:bg-transparent">
							<Table.Head class="w-16 px-4 py-3 text-center">序号</Table.Head>
							<Table.Head class="px-4 py-3">函数名称</Table.Head>
							<Table.Head class="px-4 py-3">函数标识</Table.Head>
							<Table.Head class="px-4 py-3 text-center whitespace-nowrap">启用状态</Table.Head>
							<Table.Head class="px-4 py-3 text-center whitespace-nowrap">关联任务</Table.Head>
							<Table.Head class="px-4 py-3 whitespace-nowrap">更新时间</Table.Head>
							<Table.Head class="px-4 py-3 text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#if loading && runners.length === 0}
							<Table.Row>
								<Table.Cell colspan={7} class="text-muted-foreground px-4 py-12 text-center">
									正在加载运行函数...
								</Table.Cell>
							</Table.Row>
						{:else if runners.length === 0}
							<Table.Row>
								<Table.Cell colspan={7} class="text-muted-foreground px-4 py-12 text-center">
									暂无运行函数记录
								</Table.Cell>
							</Table.Row>
						{:else}
							{#each runners as runner, index (runner.id)}
								<Table.Row>
									<Table.Cell
										class="text-muted-foreground px-4 py-3 text-center font-mono text-xs tabular-nums"
									>
										{index + 1}
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										<HoverCard.Root openDelay={200} closeDelay={100}>
											<HoverCard.Trigger>
												{#snippet child({ props })}
													<div
														{...props}
														class="block max-w-xs cursor-default truncate text-xs font-medium"
													>
														{runner.name}
													</div>
												{/snippet}
											</HoverCard.Trigger>
											<HoverCard.Content align="start" class="w-96 max-w-[calc(100vw-2rem)]">
												<p class="text-xs whitespace-normal break-words">
													{runner.description || '—'}
												</p>
											</HoverCard.Content>
										</HoverCard.Root>
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										<div class="flex flex-wrap items-center gap-1.5">
											<Badge variant="outline" class="font-mono text-xs">
												{runner.runner_key}
											</Badge>
											{#if !runner.available}
												<span
													class="bg-destructive/15 text-destructive inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium"
												>
													未注册
												</span>
											{/if}
										</div>
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center whitespace-nowrap">
										{#if runner.enabled}
											<span
												class="bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
											>
												已启用
											</span>
										{:else}
											<span
												class="bg-muted text-muted-foreground inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
											>
												已禁用
											</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center text-xs tabular-nums whitespace-nowrap">
										{runner.task_count} 个
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-xs tabular-nums whitespace-nowrap">
										{formatTimestamp(runner.updated_at)}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-right">
										<DropdownMenu.Root>
											<DropdownMenu.Trigger>
												{#snippet child({ props })}
													<Button
														variant="ghost"
														size="icon"
														class="size-8"
														aria-label="打开运行函数操作菜单"
														{...props}
													>
														<Ellipsis class="size-4" />
													</Button>
												{/snippet}
											</DropdownMenu.Trigger>
											<DropdownMenu.Content align="end" class="w-40">
												<DropdownMenu.Item onSelect={() => openEditDialog(runner)}>
													<Pencil class="size-4" />
													编辑函数
												</DropdownMenu.Item>
												<DropdownMenu.Item
													disabled={busyIds.has(runner.id)}
													onSelect={() => void handleToggle(runner)}
												>
													{#if runner.enabled}
														<Pause class="size-4" />
														禁用函数
													{:else}
														<Play class="size-4" />
														启用函数
													{/if}
												</DropdownMenu.Item>
												<DropdownMenu.Separator />
												<DropdownMenu.Item
													variant="destructive"
													disabled={busyIds.has(runner.id) ||
														runner.available ||
														runner.task_count > 0}
													onSelect={() => (deletingRunner = runner)}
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
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-lg">
		<Dialog.Header>
			<Dialog.Title>编辑运行函数</Dialog.Title>
			<Dialog.Description>
				修改运行函数
				<span class="text-foreground font-mono font-medium">{editingRunner?.runner_key}</span>
				的展示名称、说明或启停状态。
			</Dialog.Description>
		</Dialog.Header>

		<form onsubmit={handleSave} class="grid gap-4">
			<Field.Group>
				<Field.Field>
					<Field.Label for="runner-name">函数名称</Field.Label>
					<Input
						id="runner-name"
						maxlength={64}
						placeholder="例如 代理网段扫描"
						bind:value={form.name}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="runner-desc">函数说明（可选）</Field.Label>
					<Input
						id="runner-desc"
						maxlength={255}
						placeholder="简述该运行函数的职责"
						bind:value={form.description}
						disabled={saving}
					/>
				</Field.Field>

				<label class="flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm">
					<div>
						<div class="font-medium">启用运行函数</div>
						<div class="text-muted-foreground text-xs">
							禁用后新任务不可绑定该函数，已有任务也会跳过调度
						</div>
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
				<Button type="submit" disabled={saving}>
					{saving ? '保存中...' : '保存配置'}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root
	open={deletingRunner !== null}
	onOpenChange={(open) => {
		if (!open && !deleting) deletingRunner = null;
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>确认删除运行函数</AlertDialog.Title>
			<AlertDialog.Description>
				确定要删除未关联调度任务的运行函数
				<span class="text-foreground font-medium">「{deletingRunner?.name}」</span>
				（<span class="text-foreground font-mono">{deletingRunner?.runner_key}</span>）吗？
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

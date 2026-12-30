<script lang="ts">
	import { Ellipsis, Pause, Pencil, Play, Plus, Trash2 } from '@lucide/svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { toast } from 'svelte-sonner';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as HoverCard from '#lib/components/ui/hover-card/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import {
		getTaskStatusBadge,
		schedulesApi,
		type ScheduleRunner,
		type ScheduleTask,
		type ScheduleType
	} from '#lib/features/schedules/index.js';
	import { useVisibilityPoll } from '#lib/hooks/poll.svelte.js';
	import { ApiError, toastApiError } from '#lib/http.js';
	import {
		formatDurationSecs,
		formatTimestamp,
		parsePositiveInt,
		SELECT_CLASS
	} from '#lib/utils.js';

	const DEFAULT_CRON = '*/5 * * * *';
	const CRON_PRESETS = [
		{ label: '每 30 秒', expr: '*/30 * * * * *' },
		{ label: '每 5 分钟', expr: DEFAULT_CRON },
		{ label: '每小时整点', expr: '0 * * * *' },
		{ label: '每天 03:00', expr: '0 3 * * *' }
	];

	let tasks = $state<ScheduleTask[]>([]);
	let runners = $state<ScheduleRunner[]>([]);
	let loading = $state(false);
	const busyIds = new SvelteSet<number>();

	let formOpen = $state(false);
	let editingTask = $state<ScheduleTask | null>(null);
	let form = $state({
		runnerId: '',
		name: '',
		description: '',
		scheduleType: 'fixed_delay' as ScheduleType,
		interval: 60 as number | string | null,
		cron: DEFAULT_CRON,
		enabled: true
	});
	let saving = $state(false);

	let deletingTask = $state<ScheduleTask | null>(null);
	let deleting = $state(false);
	let requestSeq = 0;

	const usableRunners = $derived(runners.filter((r) => r.enabled && r.available));
	const selectedRunner = $derived(runners.find((r) => String(r.id) === form.runnerId) ?? null);
	const taskRows = $derived(tasks.map((task) => ({ task, badge: getTaskStatusBadge(task) })));

	async function loadTasks(silent = false) {
		const seq = ++requestSeq;
		if (!silent) loading = true;
		try {
			if (silent) {
				const list = await schedulesApi.list();
				if (seq !== requestSeq) return;
				tasks = list;
			} else {
				const [taskList, runnerList] = await Promise.all([
					schedulesApi.list(),
					schedulesApi.listRunners()
				]);
				if (seq !== requestSeq) return;
				tasks = taskList;
				runners = runnerList;
			}
		} catch (err) {
			if (seq !== requestSeq) return;
			if (!silent) toastApiError(err, '加载调度任务失败', '加载调度任务失败');
		} finally {
			if (seq === requestSeq) loading = false;
		}
	}

	$effect(() => {
		void loadTasks();
	});

	useVisibilityPoll(
		() => true,
		() => loadTasks(true),
		5000
	);

	function openDialog(task: ScheduleTask | null = null) {
		editingTask = task;
		if (task) {
			form = {
				runnerId: String(task.runner_id),
				name: task.name,
				description: task.description,
				scheduleType: task.schedule_type,
				interval: task.interval_secs,
				cron: task.cron_expr ?? DEFAULT_CRON,
				enabled: task.enabled
			};
		} else {
			const defaultRunner = usableRunners[0] ?? runners[0];
			form = {
				runnerId: defaultRunner ? String(defaultRunner.id) : '',
				name: '',
				description: '',
				scheduleType: 'fixed_delay',
				interval: 60,
				cron: DEFAULT_CRON,
				enabled: true
			};
		}
		formOpen = true;
	}

	async function handleSave(event: SubmitEvent) {
		event.preventDefault();

		const name = form.name.trim();
		const description = form.description.trim();
		const runnerId = Number.parseInt(form.runnerId, 10);

		if (!Number.isFinite(runnerId) || runnerId <= 0) {
			toast.error('请选择运行函数');
			return;
		}
		if (!name) {
			toast.error('请填写任务名称');
			return;
		}

		let intervalSecs: number | undefined;
		let cronExpr: string | undefined;

		if (form.scheduleType === 'fixed_delay') {
			const parsed = parsePositiveInt(form.interval);
			if (parsed === null) {
				toast.error('完成间隔必须是大于 0 的整数（秒）');
				return;
			}
			intervalSecs = parsed;
		} else {
			cronExpr = form.cron.trim();
			if (!cronExpr) {
				toast.error('请填写 Cron 表达式');
				return;
			}
		}

		const payload = {
			name,
			description,
			schedule_type: form.scheduleType,
			interval_secs: intervalSecs,
			cron_expr: cronExpr,
			enabled: form.enabled
		};

		saving = true;
		try {
			if (editingTask) {
				const updated = await schedulesApi.update(editingTask.id, {
					...payload,
					runner_id: runnerId !== editingTask.runner_id ? runnerId : undefined
				});
				requestSeq++;
				tasks = tasks.map((t) => (t.id === updated.id ? updated : t));
				toast.success(`已更新「${updated.name}」调度配置`);
			} else {
				const created = await schedulesApi.create({ ...payload, runner_id: runnerId });
				requestSeq++;
				tasks = [...tasks, created];
				toast.success(`已创建调度任务「${created.name}」`);
			}
			formOpen = false;
		} catch (err) {
			toastApiError(err, '保存调度任务配置失败');
		} finally {
			saving = false;
		}
	}

	async function withTaskBusy(id: number, action: () => Promise<void>) {
		busyIds.add(id);
		try {
			await action();
		} finally {
			busyIds.delete(id);
		}
	}

	async function handleToggle(task: ScheduleTask) {
		await withTaskBusy(task.id, async () => {
			try {
				const updated = await schedulesApi.update(task.id, { enabled: !task.enabled });
				requestSeq++;
				tasks = tasks.map((t) => (t.id === updated.id ? updated : t));
				toast.success(updated.enabled ? `已启用「${updated.name}」` : `已暂停「${updated.name}」`);
			} catch (err) {
				toastApiError(err, '切换启停失败');
			}
		});
	}

	async function handleRun(task: ScheduleTask) {
		await withTaskBusy(task.id, async () => {
			try {
				const res = await schedulesApi.triggerRun(task.id);
				requestSeq++;
				toast.success(res.message || `已触发「${task.name}」`);
				tasks = tasks.map((t) =>
					t.id === task.id ? { ...t, is_running: true, status: 'running' } : t
				);
			} catch (err) {
				if (err instanceof ApiError && err.status === 409) {
					toast.warning(err.message);
				} else {
					toastApiError(err, '触发任务失败');
				}
			}
		});
	}

	async function handleConfirmDelete() {
		const target = deletingTask;
		if (!target) return;
		deleting = true;
		try {
			await schedulesApi.remove(target.id);
			requestSeq++;
			tasks = tasks.filter((t) => t.id !== target.id);
			toast.success(`已删除调度任务「${target.name}」`);
			deletingTask = null;
		} catch (err) {
			toastApiError(err, '删除调度任务失败');
		} finally {
			deleting = false;
		}
	}
</script>

<svelte:head>
	<title>调度任务</title>
</svelte:head>

<div class="space-y-6">
	<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
		<div>
			<h1 class="text-2xl font-semibold tracking-tight">调度任务</h1>
			<p class="text-muted-foreground text-sm">
				同一运行函数可绑定多条不同周期任务，支持「完成后间隔 / Cron 表达式」两种调度模式
			</p>
		</div>
		<Button size="sm" onclick={() => openDialog()} disabled={usableRunners.length === 0}>
			<Plus class="size-4" />
			新增任务
		</Button>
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
							<Table.Head class="px-4 py-3">任务名称</Table.Head>
							<Table.Head class="px-4 py-3">运行函数</Table.Head>
							<Table.Head class="px-4 py-3">调度配置</Table.Head>
							<Table.Head class="px-4 py-3 text-center whitespace-nowrap">启用状态</Table.Head>
							<Table.Head class="px-4 py-3 text-center whitespace-nowrap">执行状态</Table.Head>
							<Table.Head class="px-4 py-3 text-center whitespace-nowrap">累计执行</Table.Head>
							<Table.Head class="px-4 py-3 whitespace-nowrap">上次完成时间</Table.Head>
							<Table.Head class="px-4 py-3 whitespace-nowrap">下次计划时间</Table.Head>
							<Table.Head class="px-4 py-3">最近错误</Table.Head>
							<Table.Head class="px-4 py-3 text-right">操作</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#if loading && tasks.length === 0}
							<Table.Row>
								<Table.Cell colspan={11} class="text-muted-foreground px-4 py-12 text-center">
									正在加载调度任务...
								</Table.Cell>
							</Table.Row>
						{:else if tasks.length === 0}
							<Table.Row>
								<Table.Cell colspan={11} class="text-muted-foreground px-4 py-12 text-center">
									暂无调度任务，点击右上角「新增任务」添加
								</Table.Cell>
							</Table.Row>
						{:else}
							{#each taskRows as { task, badge }, index (task.id)}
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
														{task.name}
													</div>
												{/snippet}
											</HoverCard.Trigger>
											<HoverCard.Content align="start" class="w-96 max-w-[calc(100vw-2rem)]">
												<p class="text-xs whitespace-normal break-words">
													{task.description || '—'}
												</p>
											</HoverCard.Content>
										</HoverCard.Root>
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										<div class="flex flex-wrap items-center gap-1.5">
											<span class="text-xs font-medium">
												{task.runner_name || '—'}
											</span>
											{#if !task.runner_enabled}
												<span
													class="bg-amber-500/15 text-amber-600 dark:text-amber-400 inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium"
												>
													已禁用
												</span>
											{:else if !task.runner_available}
												<span
													class="bg-destructive/15 text-destructive inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium"
												>
													未注册
												</span>
											{/if}
										</div>
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										<div class="text-muted-foreground text-xs whitespace-nowrap">
											{#if task.schedule_type === 'cron'}
												Cron
												<span class="text-foreground font-mono font-medium">
													{task.cron_expr || '—'}
												</span>
											{:else}
												完成后间隔
												<span class="text-foreground font-medium tabular-nums">
													{formatDurationSecs(task.interval_secs)}
												</span>
											{/if}
										</div>
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center whitespace-nowrap">
										{#if task.enabled}
											<span
												class="bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
											>
												已启用
											</span>
										{:else}
											<span
												class="bg-muted text-muted-foreground inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium"
											>
												已暂停
											</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center whitespace-nowrap">
										<span
											class="inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium {badge.className}"
										>
											{badge.text}
										</span>
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-center text-xs tabular-nums whitespace-nowrap">
										{task.run_count} 次
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-xs tabular-nums whitespace-nowrap">
										{formatTimestamp(task.last_finished_at)}
									</Table.Cell>
									<Table.Cell class="px-4 py-3 text-xs tabular-nums whitespace-nowrap">
										{task.enabled ? formatTimestamp(task.next_run_at) : '—'}
									</Table.Cell>
									<Table.Cell class="px-4 py-3">
										{#if task.last_error}
											<span
												class="text-destructive line-clamp-2 max-w-56 text-xs whitespace-normal"
												title={task.last_error}
											>
												{task.last_error}
											</span>
										{:else}
											<span class="text-muted-foreground text-xs">—</span>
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
														aria-label="打开调度任务操作菜单"
														{...props}
													>
														<Ellipsis class="size-4" />
													</Button>
												{/snippet}
											</DropdownMenu.Trigger>
											<DropdownMenu.Content align="end" class="w-44">
												<DropdownMenu.Item onSelect={() => openDialog(task)}>
													<Pencil class="size-4" />
													编辑任务
												</DropdownMenu.Item>
												<DropdownMenu.Item
													disabled={busyIds.has(task.id)}
													onSelect={() => void handleToggle(task)}
												>
													{#if task.enabled}
														<Pause class="size-4" />
														暂停调度
													{:else}
														<Play class="size-4" />
														启用调度
													{/if}
												</DropdownMenu.Item>
												<DropdownMenu.Item
													disabled={busyIds.has(task.id) ||
														task.is_running ||
														!task.runner_enabled ||
														!task.runner_available}
													onSelect={() => void handleRun(task)}
												>
													<Play class="size-4" />
													立即执行
												</DropdownMenu.Item>
												<DropdownMenu.Separator />
												<DropdownMenu.Item
													variant="destructive"
													disabled={busyIds.has(task.id) || task.is_running}
													onSelect={() => (deletingTask = task)}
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

<Dialog.Root
	open={formOpen}
	onOpenChange={(next) => {
		if (!next && saving) return;
		formOpen = next;
	}}
>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-lg">
		<Dialog.Header>
			<Dialog.Title>{editingTask ? '编辑调度任务' : '新增调度任务'}</Dialog.Title>
			<Dialog.Description>
				{#if editingTask}
					修改 <span class="text-foreground font-medium">「{editingTask.name}」</span> 的运行函数绑定、调度模式或周期后将立即唤醒调度器生效。
				{:else}
					选择已启用的运行函数并为其创建新的调度任务实例（同一运行函数可创建多条不同周期的任务）。
				{/if}
			</Dialog.Description>
		</Dialog.Header>

		<form onsubmit={handleSave} class="grid gap-4">
			<Field.Group>
				<Field.Field>
					<Field.Label for="task-runner-id">绑定运行函数</Field.Label>
					<select
						id="task-runner-id"
						bind:value={form.runnerId}
						disabled={saving}
						class={SELECT_CLASS}
					>
						{#each runners as runner (runner.id)}
							<option
								value={String(runner.id)}
								disabled={(!runner.enabled || !runner.available) &&
									editingTask?.runner_id !== runner.id}
							>
								{runner.name}{!runner.enabled
									? ' [已禁用]'
									: !runner.available
										? ' [未注册]'
										: ''}
							</option>
						{/each}
					</select>
					{#if selectedRunner}
						<Field.Description>{selectedRunner.description || '—'}</Field.Description>
					{/if}
				</Field.Field>

				<Field.Field>
					<Field.Label for="task-name">任务名称</Field.Label>
					<Input
						id="task-name"
						maxlength={64}
						placeholder="例如 夜间全网段扫描"
						bind:value={form.name}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="task-desc">任务说明（可选）</Field.Label>
					<Input
						id="task-desc"
						maxlength={255}
						placeholder="简述该调度任务的职责"
						bind:value={form.description}
						disabled={saving}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="task-schedule-type">调度模式</Field.Label>
					<select
						id="task-schedule-type"
						bind:value={form.scheduleType}
						disabled={saving}
						class={SELECT_CLASS}
					>
						<option value="fixed_delay">完成后间隔执行（Fixed Delay）</option>
						<option value="cron">Cron 表达式定时执行</option>
					</select>
				</Field.Field>

				{#if form.scheduleType === 'fixed_delay'}
					<Field.Field>
						<Field.Label for="task-interval">完成后等待间隔（秒）</Field.Label>
						<Input
							id="task-interval"
							type="number"
							min="1"
							bind:value={form.interval}
							disabled={saving}
						/>
						<Field.Description>
							上一个任务执行完成后，再等待该秒数触发下一次执行。
						</Field.Description>
					</Field.Field>
				{:else}
					<Field.Field>
						<Field.Label for="task-cron">Cron 表达式（本地时区）</Field.Label>
						<Input
							id="task-cron"
							class="font-mono"
							placeholder="例如 */5 * * * * 或 0 3 * * *"
							bind:value={form.cron}
							disabled={saving}
						/>
						<Field.Description>
							支持标准 5 段（分 时 日 月 周）、6 段（秒 分 时 日 月 周）及 @hourly / @daily 等别名。
						</Field.Description>
						<div class="flex flex-wrap gap-1.5 pt-1">
							{#each CRON_PRESETS as preset (preset.expr)}
								<button
									type="button"
									class="bg-secondary text-secondary-foreground hover:bg-secondary/80 cursor-pointer rounded-md px-2 py-1 text-xs transition-colors"
									disabled={saving}
									onclick={() => (form.cron = preset.expr)}
								>
									{preset.label}
								</button>
							{/each}
						</div>
					</Field.Field>
				{/if}

				<label class="flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm">
					<div>
						<div class="font-medium">启用调度任务</div>
						<div class="text-muted-foreground text-xs">关闭后不会自动周期运行，但仍可手动执行</div>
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
					{saving ? '保存中...' : editingTask ? '保存配置' : '创建任务'}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root
	open={deletingTask !== null}
	onOpenChange={(open) => {
		if (!open && !deleting) deletingTask = null;
	}}
>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>确认删除调度任务</AlertDialog.Title>
			<AlertDialog.Description>
				确定要删除调度任务
				<span class="text-foreground font-medium">「{deletingTask?.name}」</span>吗？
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

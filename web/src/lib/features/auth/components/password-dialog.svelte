<script lang="ts">
	import { toast } from 'svelte-sonner';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { ApiError } from '#lib/http.js';
	import { authApi } from '../api.js';

	interface Props {
		open: boolean;
		onSuccess?: () => void | Promise<void>;
	}

	let { open = $bindable(false), onSuccess }: Props = $props();

	let currentPassword = $state('');
	let newPassword = $state('');
	let confirmPassword = $state('');
	let submitting = $state(false);
	let errorMessage = $state('');

	$effect(() => {
		if (open) {
			currentPassword = '';
			newPassword = '';
			confirmPassword = '';
			errorMessage = '';
		}
	});

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = '';

		if (!currentPassword || !newPassword) {
			errorMessage = '请填写完整密码信息';
			return;
		}
		if (!newPassword.trim() || newPassword.length < 6) {
			errorMessage = '新密码长度不能少于 6 位且不能全为空白字符';
			return;
		}
		if (newPassword.length > 256) {
			errorMessage = '新密码长度不能超过 256 个字符';
			return;
		}
		if (newPassword === currentPassword) {
			errorMessage = '新密码不能与当前密码相同';
			return;
		}
		if (newPassword !== confirmPassword) {
			errorMessage = '两次输入的新密码不一致';
			return;
		}

		submitting = true;
		try {
			await authApi.changePassword(currentPassword, newPassword);
			open = false;
			toast.success('密码已更新，请使用新密码重新登录');
			await onSuccess?.();
		} catch (err) {
			if (err instanceof ApiError && err.status === 401) return;
			const message = err instanceof ApiError ? err.message : '修改密码失败';
			errorMessage = message;
			toast.error(message);
		} finally {
			submitting = false;
		}
	}
</script>

<Dialog.Root
	{open}
	onOpenChange={(next) => {
		if (!next && submitting) return;
		open = next;
	}}
>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>修改登录密码</Dialog.Title>
			<Dialog.Description>验证当前密码后即可更新为新密码（至少 6 位字符）。</Dialog.Description>
		</Dialog.Header>

		<form onsubmit={handleSubmit} class="grid gap-4">
			{#if errorMessage}
				<div
					role="alert"
					class="border-destructive/30 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-sm"
				>
					{errorMessage}
				</div>
			{/if}

			<Field.Group>
				<Field.Field>
					<Field.Label for="dialog-current-password">当前密码</Field.Label>
					<Input
						id="dialog-current-password"
						type="password"
						autocomplete="current-password"
						bind:value={currentPassword}
						disabled={submitting}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="dialog-new-password">新密码</Field.Label>
					<Input
						id="dialog-new-password"
						type="password"
						autocomplete="new-password"
						placeholder="至少 6 位字符"
						bind:value={newPassword}
						disabled={submitting}
					/>
				</Field.Field>

				<Field.Field>
					<Field.Label for="dialog-confirm-password">确认新密码</Field.Label>
					<Input
						id="dialog-confirm-password"
						type="password"
						autocomplete="new-password"
						placeholder="再次输入新密码"
						bind:value={confirmPassword}
						disabled={submitting}
					/>
				</Field.Field>
			</Field.Group>

			<Dialog.Footer class="pt-2">
				<Button type="button" variant="outline" onclick={() => (open = false)} disabled={submitting}>
					取消
				</Button>
				<Button type="submit" disabled={submitting}>
					{submitting ? '提交中...' : '确认修改'}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

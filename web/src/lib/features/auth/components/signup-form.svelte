<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { Eye, EyeOff, LoaderCircle, Lock, ShieldCheck, User } from '@lucide/svelte';
	import type { ComponentProps } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { ApiError } from '#lib/http.js';
	import { cn } from '#lib/utils.js';
	import { authApi } from '../api.js';
	import { sanitizeRedirectTarget } from '../guard.js';
	import { auth } from '../state.svelte.js';

	interface Props extends ComponentProps<typeof Card.Root> {
		redirectTo?: string;
	}

	let { redirectTo = '/', class: className, ...restProps }: Props = $props();

	const id = $props.id();
	const nextUrl = $derived(
		sanitizeRedirectTarget(page.url.searchParams.get('redirect'), redirectTo)
	);

	let username = $state('');
	let password = $state('');
	let confirmPassword = $state('');
	let showPassword = $state(false);
	let showConfirmPassword = $state(false);
	let submitting = $state(false);
	let usernameError = $state('');
	let passwordError = $state('');
	let confirmPasswordError = $state('');
	let formError = $state('');
	let allowRegistration = $state<boolean | null>(null);

	$effect(() => {
		if (auth.isVerified && !submitting) {
			void goto(nextUrl, { replaceState: true });
		}
	});

	$effect(() => {
		let cancelled = false;
		void authApi
			.config()
			.then((cfg) => {
				if (!cancelled) allowRegistration = cfg.allow_registration;
			})
			.catch(() => {
				if (!cancelled) allowRegistration = false;
			});
		return () => {
			cancelled = true;
		};
	});

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		usernameError = '';
		passwordError = '';
		confirmPasswordError = '';
		formError = '';

		const trimmedUsername = username.trim();
		if (trimmedUsername.length < 3 || trimmedUsername.length > 32) {
			usernameError = '用户名长度须在 3 到 32 个字符之间';
		} else if (!/^[A-Za-z0-9_.-]+$/.test(trimmedUsername)) {
			usernameError = '用户名仅支持英文字母、数字及 _ - .';
		}

		if (!password.trim() || password.length < 6) {
			passwordError = '密码长度不能少于 6 位且不能全为空白字符';
		} else if (password.length > 256) {
			passwordError = '密码长度不能超过 256 字节';
		}

		if (!confirmPassword) {
			confirmPasswordError = '请再次输入密码以确认';
		} else if (confirmPassword !== password) {
			confirmPasswordError = '两次输入的密码不一致';
		}

		if (usernameError || passwordError || confirmPasswordError) {
			return;
		}

		submitting = true;
		try {
			const res = await authApi.register(trimmedUsername, password);
			auth.setToken(res.access_token);
			const me = await authApi.me({ skipAuthRedirect: true });
			auth.setUser(me, res.access_token);

			toast.success('账号注册成功');
			await goto(nextUrl, { replaceState: true });
		} catch (err) {
			auth.logout();
			const message = err instanceof ApiError ? err.message : '注册失败，请检查网络连接';
			formError = message;
			toast.error(message);
		} finally {
			submitting = false;
		}
	}
</script>

<Card.Root class={cn('mx-auto w-full max-w-sm shadow-sm', className)} {...restProps}>
	<Card.Header>
		<Card.Title class="text-2xl">创建账号</Card.Title>
		<Card.Description>填写用户名与登录密码以注册 ProxyScanner 控制台账号</Card.Description>
	</Card.Header>
	<Card.Content>
		{#if allowRegistration === null}
			<div class="text-muted-foreground flex items-center justify-center gap-2 py-8 text-sm">
				<LoaderCircle class="size-4 animate-spin" />
				正在检查注册配置...
			</div>
		{:else if !allowRegistration}
			<div class="space-y-4 py-2 text-center">
				<div
					class="bg-muted/60 text-muted-foreground rounded-lg border px-4 py-4 text-sm leading-relaxed"
				>
					当前系统已关闭公开注册，如需创建账号请联系管理员开启 <code class="text-foreground font-mono text-xs">ALLOW_REGISTRATION</code>。
				</div>
				<Button href="/login" class="w-full">返回登录</Button>
			</div>
		{:else}
		<form onsubmit={handleSubmit} novalidate>
			<Field.Group>
				{#if formError}
					<div
						role="alert"
						class="border-destructive/30 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-sm"
					>
						{formError}
					</div>
				{/if}

				<Field.Field data-invalid={Boolean(usernameError) || undefined}>
					<Field.Label for="username-{id}">用户名</Field.Label>
					<div class="relative">
						<User
							class="text-muted-foreground pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2"
						/>
						<Input
							id="username-{id}"
							name="username"
							type="text"
							autocomplete="username"
							placeholder="3-32 位字母、数字或 _ - ."
							class="pl-9"
							aria-invalid={Boolean(usernameError)}
							bind:value={username}
							disabled={submitting}
							oninput={() => {
								if (usernameError) usernameError = '';
								if (formError) formError = '';
							}}
							required
						/>
					</div>
					{#if usernameError}
						<Field.Error>{usernameError}</Field.Error>
					{:else}
						<Field.Description>支持英文字母、数字及下划线、短横线或点号。</Field.Description>
					{/if}
				</Field.Field>

				<Field.Field data-invalid={Boolean(passwordError) || undefined}>
					<Field.Label for="password-{id}">密码</Field.Label>
					<div class="relative">
						<Lock
							class="text-muted-foreground pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2"
						/>
						<Input
							id="password-{id}"
							name="password"
							type={showPassword ? 'text' : 'password'}
							autocomplete="new-password"
							placeholder="至少 6 位字符"
							class="pr-9 pl-9"
							aria-invalid={Boolean(passwordError)}
							bind:value={password}
							disabled={submitting}
							oninput={() => {
								if (passwordError) passwordError = '';
								if (confirmPasswordError && confirmPassword === password) {
									confirmPasswordError = '';
								}
								if (formError) formError = '';
							}}
							required
						/>
						<button
							type="button"
							class="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2 cursor-pointer rounded-xs p-0.5 transition-colors disabled:pointer-events-none disabled:opacity-50"
							aria-label={showPassword ? '隐藏密码' : '显示密码'}
							disabled={submitting}
							onclick={() => (showPassword = !showPassword)}
						>
							{#if showPassword}
								<EyeOff class="size-4" />
							{:else}
								<Eye class="size-4" />
							{/if}
						</button>
					</div>
					{#if passwordError}
						<Field.Error>{passwordError}</Field.Error>
					{:else}
						<Field.Description>密码长度至少 6 位字符。</Field.Description>
					{/if}
				</Field.Field>

				<Field.Field data-invalid={Boolean(confirmPasswordError) || undefined}>
					<Field.Label for="confirm-password-{id}">确认密码</Field.Label>
					<div class="relative">
						<ShieldCheck
							class="text-muted-foreground pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2"
						/>
						<Input
							id="confirm-password-{id}"
							name="confirmPassword"
							type={showConfirmPassword ? 'text' : 'password'}
							autocomplete="new-password"
							placeholder="请再次输入密码"
							class="pr-9 pl-9"
							aria-invalid={Boolean(confirmPasswordError)}
							bind:value={confirmPassword}
							disabled={submitting}
							oninput={() => {
								if (confirmPasswordError) confirmPasswordError = '';
								if (formError) formError = '';
							}}
							required
						/>
						<button
							type="button"
							class="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2 cursor-pointer rounded-xs p-0.5 transition-colors disabled:pointer-events-none disabled:opacity-50"
							aria-label={showConfirmPassword ? '隐藏确认密码' : '显示确认密码'}
							disabled={submitting}
							onclick={() => (showConfirmPassword = !showConfirmPassword)}
						>
							{#if showConfirmPassword}
								<EyeOff class="size-4" />
							{:else}
								<Eye class="size-4" />
							{/if}
						</button>
					</div>
					{#if confirmPasswordError}
						<Field.Error>{confirmPasswordError}</Field.Error>
					{/if}
				</Field.Field>

				<Field.Field>
					<Button type="submit" class="w-full" disabled={submitting}>
						{#if submitting}
							<LoaderCircle class="size-4 animate-spin" />
							正在创建账号...
						{:else}
							注册并登录
						{/if}
					</Button>
					<Field.Description class="text-center">
						已有账号？
						<a href="/login" class="text-foreground underline underline-offset-4">立即登录</a>
					</Field.Description>
				</Field.Field>
			</Field.Group>
		</form>
		{/if}
	</Card.Content>
</Card.Root>

<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { Eye, EyeOff, LoaderCircle, Lock, User } from '@lucide/svelte';
	import { toast } from 'svelte-sonner';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import {
		Field,
		FieldDescription,
		FieldError,
		FieldGroup,
		FieldLabel
	} from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { ApiError } from '#lib/http.js';
	import { authApi } from '../api.js';
	import { sanitizeRedirectTarget } from '../guard.js';
	import { auth } from '../state.svelte.js';

	interface Props {
		redirectTo?: string;
	}

	let { redirectTo = '/' }: Props = $props();

	const id = $props.id();
	const nextUrl = $derived(
		sanitizeRedirectTarget(page.url.searchParams.get('redirect'), redirectTo)
	);

	let username = $state('');
	let password = $state('');
	let showPassword = $state(false);
	let submitting = $state(false);
	let usernameError = $state('');
	let passwordError = $state('');
	let formError = $state('');
	let allowRegistration = $state(false);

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
		formError = '';

		const trimmedUsername = username.trim();
		if (!trimmedUsername) {
			usernameError = '请输入管理员用户名';
		}
		if (!password) {
			passwordError = '请输入登录密码';
		}
		if (usernameError || passwordError) {
			return;
		}

		submitting = true;
		try {
			const res = await authApi.login(trimmedUsername, password);
			auth.setToken(res.access_token);
			const me = await authApi.me({ skipAuthRedirect: true });
			auth.setUser(me, res.access_token);

			toast.success('登录成功');
			await goto(nextUrl, { replaceState: true });
		} catch (err) {
			auth.logout();
			const message = err instanceof ApiError ? err.message : '登录失败，请检查网络连接';
			formError = message;
			toast.error(message);
		} finally {
			submitting = false;
		}
	}
</script>

<Card.Root class="mx-auto w-full max-w-sm shadow-sm">
	<Card.Header>
		<Card.Title class="text-2xl">管理员登录</Card.Title>
		<Card.Description>输入您的管理员账号与密码以访问 ProxyScanner 控制台</Card.Description>
	</Card.Header>
	<Card.Content>
		<form onsubmit={handleSubmit} novalidate>
			<FieldGroup>
				{#if formError}
					<div
						role="alert"
						class="border-destructive/30 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-sm"
					>
						{formError}
					</div>
				{/if}

				<Field data-invalid={Boolean(usernameError) || undefined}>
					<FieldLabel for="username-{id}">用户名</FieldLabel>
					<div class="relative">
						<User
							class="text-muted-foreground pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2"
						/>
						<Input
							id="username-{id}"
							name="username"
							type="text"
							autocomplete="username"
							placeholder="请输入用户名"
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
						<FieldError>{usernameError}</FieldError>
					{/if}
				</Field>

				<Field data-invalid={Boolean(passwordError) || undefined}>
					<FieldLabel for="password-{id}">密码</FieldLabel>
					<div class="relative">
						<Lock
							class="text-muted-foreground pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2"
						/>
						<Input
							id="password-{id}"
							name="password"
							type={showPassword ? 'text' : 'password'}
							autocomplete="current-password"
							placeholder="请输入密码"
							class="pr-9 pl-9"
							aria-invalid={Boolean(passwordError)}
							bind:value={password}
							disabled={submitting}
							oninput={() => {
								if (passwordError) passwordError = '';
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
						<FieldError>{passwordError}</FieldError>
					{/if}
				</Field>

				<Field>
					<Button type="submit" class="w-full" disabled={submitting}>
						{#if submitting}
							<LoaderCircle class="size-4 animate-spin" />
							正在登录...
						{:else}
							登录控制台
						{/if}
					</Button>
					{#if allowRegistration}
						<FieldDescription class="text-center">
							还没有账号？
							<a href="/signup" class="text-foreground underline underline-offset-4">创建账号</a>
						</FieldDescription>
					{/if}
				</Field>
			</FieldGroup>
		</form>
	</Card.Content>
</Card.Root>

<script lang="ts">
	import { page } from '$app/state';
	import { LoaderCircle, Moon, Sun } from '@lucide/svelte';
	import { mode, toggleMode } from 'mode-watcher';
	import { toast } from 'svelte-sonner';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Separator } from '#lib/components/ui/separator/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { auth, buildLoginRedirectUrl, PasswordDialog } from '#lib/features/auth/index.js';
	import { redirectToLogin } from '#lib/http.js';
	import { AppSidebar, resolveBreadcrumb } from '#lib/layout/index.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const breadcrumbMeta = $derived(resolveBreadcrumb(page.url.pathname));
	let passwordDialogOpen = $state(false);

	// 运行时兜底：登出、跨标签页失效或接口 401 时立即返回登录页
	$effect(() => {
		if (!auth.isVerified) {
			void redirectToLogin(buildLoginRedirectUrl(page.url));
		}
	});

	async function handleLogout(showToast = true) {
		passwordDialogOpen = false;
		const redirect = redirectToLogin('/login');
		auth.logout();
		if (showToast) {
			toast.success('已退出登录');
		}
		await redirect;
	}
</script>

{#if !auth.isVerified}
	<div class="flex min-h-svh items-center justify-center">
		<div class="text-muted-foreground flex items-center gap-2 text-sm">
			<LoaderCircle class="size-4 animate-spin" />
			正在验证登录状态...
		</div>
	</div>
{:else}
	<Sidebar.Provider>
		<AppSidebar
			onOpenPassword={() => (passwordDialogOpen = true)}
			onLogout={() => void handleLogout(true)}
		/>
		<Sidebar.Inset>
			<header
				class="bg-background/95 sticky top-0 z-20 flex h-14 shrink-0 items-center justify-between gap-2 border-b px-4 backdrop-blur-sm"
			>
				<div class="flex items-center gap-2">
					<Sidebar.Trigger class="-ms-1" />
					<Separator
						orientation="vertical"
						class="me-2 data-vertical:h-4 data-vertical:self-auto"
					/>
					<Breadcrumb.Root>
						<Breadcrumb.List>
							{#if breadcrumbMeta.group}
								<Breadcrumb.Item class="hidden md:block">
									<Breadcrumb.Link href={breadcrumbMeta.groupUrl ?? '/'}>
										{breadcrumbMeta.group}
									</Breadcrumb.Link>
								</Breadcrumb.Item>
								<Breadcrumb.Separator class="hidden md:block" />
							{/if}
							<Breadcrumb.Item>
								<Breadcrumb.Page>{breadcrumbMeta.title}</Breadcrumb.Page>
							</Breadcrumb.Item>
						</Breadcrumb.List>
					</Breadcrumb.Root>
				</div>

				<Button
					variant="ghost"
					size="icon"
					aria-label="切换明暗主题"
					onclick={() => toggleMode()}
				>
					{#if mode.current === 'dark'}
						<Sun class="size-4" />
					{:else}
						<Moon class="size-4" />
					{/if}
				</Button>
			</header>

			<main class="flex flex-1 flex-col gap-4 p-4 md:p-6">
				{@render children()}
			</main>
		</Sidebar.Inset>
	</Sidebar.Provider>

	<PasswordDialog bind:open={passwordDialogOpen} onSuccess={() => handleLogout(false)} />
{/if}

<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { LoaderCircle } from '@lucide/svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { ensureAuthenticatedSession } from '#lib/features/auth/index.js';

	let checking = $state(true);

	// 访问未知路径时同样先做鉴权：未登录一律跳转至登录页，已登录才显示错误提示
	$effect(() => {
		void ensureAuthenticatedSession().then((authenticated) => {
			if (!authenticated) {
				void goto('/login', { replaceState: true });
				return;
			}
			checking = false;
		});
	});
</script>

{#if checking}
	<div class="flex min-h-svh items-center justify-center">
		<div class="text-muted-foreground flex items-center gap-2 text-sm">
			<LoaderCircle class="size-4 animate-spin" />
			正在验证登录状态...
		</div>
	</div>
{:else}
	<div class="flex min-h-svh flex-col items-center justify-center gap-4 px-4 text-center">
		<div class="text-4xl font-semibold tabular-nums">{page.status}</div>
		<p class="text-muted-foreground text-sm">
			{page.error?.message || '页面不存在或无法访问'}
		</p>
		<Button onclick={() => void goto('/', { replaceState: true })}>返回控制台首页</Button>
	</div>
{/if}

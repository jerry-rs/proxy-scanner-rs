<script lang="ts">
	import './layout.css';
	import { ModeWatcher } from 'mode-watcher';
	import favicon from '#lib/assets/favicon.svg';
	import { Toaster } from '#lib/components/ui/sonner/index.js';
	import { auth, TOKEN_STORAGE_KEY } from '#lib/features/auth/index.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	// 监听跨标签页 localStorage Token 变更（例如在其他标签页退出登录）
	$effect(() => {
		if (typeof window === 'undefined') return;
		const onStorage = (event: StorageEvent) => {
			if (event.key === null || event.key === TOKEN_STORAGE_KEY) {
				auth.syncFromStorage();
			}
		};
		window.addEventListener('storage', onStorage);
		return () => window.removeEventListener('storage', onStorage);
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<ModeWatcher />
<Toaster richColors position="top-right" />

{@render children()}

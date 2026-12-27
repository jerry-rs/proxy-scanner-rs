<script lang="ts">
	import { Radar } from '@lucide/svelte';
	import { SignupForm } from '#lib/features/auth/index.js';
</script>

<svelte:head>
	<title>注册</title>
</svelte:head>

<div class="bg-muted/40 flex min-h-svh w-full flex-col items-center justify-center gap-6 px-4 py-12">
	<div class="flex flex-col items-center gap-2 text-center">
		<div
			class="bg-primary text-primary-foreground flex size-11 items-center justify-center rounded-xl shadow-xs"
		>
			<Radar class="size-5" />
		</div>
		<h1 class="text-2xl font-semibold tracking-tight">ProxyScanner</h1>
		<p class="text-muted-foreground text-sm">局域网 Clash 代理自动扫描与多目标测速控制台</p>
	</div>

	<SignupForm />
</div>

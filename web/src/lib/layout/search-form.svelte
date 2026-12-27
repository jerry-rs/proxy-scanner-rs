<script lang="ts">
	import SearchIcon from '@lucide/svelte/icons/search';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { Label } from '#lib/components/ui/label/index.js';
	import type { WithElementRef } from '#lib/utils.js';
	import type { HTMLFormAttributes } from 'svelte/elements';

	interface Props extends WithElementRef<HTMLFormAttributes> {
		value?: string;
		placeholder?: string;
	}

	let {
		ref = $bindable(null),
		value = $bindable(''),
		placeholder = '筛选导航菜单...',
		...restProps
	}: Props = $props();
</script>

<form
	bind:this={ref}
	onsubmit={(event) => event.preventDefault()}
	{...restProps}
>
	<Sidebar.Group class="py-0">
		<Sidebar.GroupContent class="relative">
			<Label for="sidebar-search" class="sr-only">搜索菜单</Label>
			<Sidebar.Input id="sidebar-search" {placeholder} class="ps-8" bind:value />
			<SearchIcon
				class="pointer-events-none absolute start-2 top-1/2 size-4 -translate-y-1/2 opacity-50 select-none"
			/>
		</Sidebar.GroupContent>
	</Sidebar.Group>
</form>

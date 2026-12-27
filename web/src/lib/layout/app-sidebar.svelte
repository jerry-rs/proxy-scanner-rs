<script lang="ts">
	import { page } from '$app/state';
	import { ChevronsUpDown, KeyRound, LogOut, Radar, User } from '@lucide/svelte';
	import type { ComponentProps } from 'svelte';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { auth } from '#lib/features/auth/index.js';
	import { isNavActive, NAV_GROUPS } from './nav.js';
	import SearchForm from './search-form.svelte';

	interface Props extends ComponentProps<typeof Sidebar.Root> {
		onOpenPassword?: () => void;
		onLogout?: () => void;
	}

	let {
		ref = $bindable(null),
		onOpenPassword,
		onLogout,
		...restProps
	}: Props = $props();

	let query = $state('');
	const currentPath = $derived(page.url.pathname);

	const filteredGroups = $derived.by(() => {
		const q = query.trim().toLowerCase();
		if (!q) return NAV_GROUPS;
		return NAV_GROUPS.map((group) => ({
			...group,
			items: group.items.filter(
				(item) =>
					item.title.toLowerCase().includes(q) || item.keywords.toLowerCase().includes(q)
			)
		})).filter((group) => group.items.length > 0);
	});
</script>

<Sidebar.Root {...restProps} bind:ref>
	<Sidebar.Header>
		<Sidebar.Menu>
			<Sidebar.MenuItem>
				<Sidebar.MenuButton size="lg">
					{#snippet child({ props })}
						<a href="/" {...props}>
							<div
								class="bg-sidebar-primary text-sidebar-primary-foreground flex aspect-square size-8 items-center justify-center rounded-lg"
							>
								<Radar class="size-4" />
							</div>
							<div class="flex flex-col gap-0.5 leading-none">
								<span class="font-semibold">ProxyScanner</span>
								<span class="text-muted-foreground text-xs">代理控制台</span>
							</div>
						</a>
					{/snippet}
				</Sidebar.MenuButton>
			</Sidebar.MenuItem>
		</Sidebar.Menu>
		<SearchForm bind:value={query} />
	</Sidebar.Header>

	<Sidebar.Content>
		{#each filteredGroups as group, index (group.title ?? index)}
			<Sidebar.Group>
				{#if group.title}
					<Sidebar.GroupLabel>{group.title}</Sidebar.GroupLabel>
				{/if}
				<Sidebar.GroupContent>
					<Sidebar.Menu>
						{#each group.items as item (item.url)}
							<Sidebar.MenuItem>
								<Sidebar.MenuButton isActive={isNavActive(currentPath, item.url)}>
									{#snippet child({ props })}
										<a href={item.url} {...props}>
											<item.icon class="size-4" />
											<span>{item.title}</span>
										</a>
									{/snippet}
								</Sidebar.MenuButton>
							</Sidebar.MenuItem>
						{/each}
					</Sidebar.Menu>
				</Sidebar.GroupContent>
			</Sidebar.Group>
		{/each}
	</Sidebar.Content>

	{#if auth.user}
		<Sidebar.Footer>
			<Sidebar.Menu>
				<Sidebar.MenuItem>
					<DropdownMenu.Root>
						<DropdownMenu.Trigger>
							{#snippet child({ props })}
								<Sidebar.MenuButton
									size="lg"
									class="data-[state=open]:bg-sidebar-accent data-[state=open]:text-sidebar-accent-foreground"
									{...props}
								>
									<div
										class="bg-muted text-foreground flex aspect-square size-8 items-center justify-center rounded-lg"
									>
										<User class="size-4" />
									</div>
									<div class="grid flex-1 text-start text-sm leading-tight">
										<span class="truncate font-medium">{auth.user?.username}</span>
										<span class="text-muted-foreground truncate text-xs">已登录账号</span>
									</div>
									<ChevronsUpDown class="ms-auto size-4" />
								</Sidebar.MenuButton>
							{/snippet}
						</DropdownMenu.Trigger>
						<DropdownMenu.Content
							class="w-(--bits-dropdown-menu-anchor-width) min-w-52 rounded-lg"
							side="top"
							align="start"
						>
							<DropdownMenu.Label class="font-normal">
								<div class="flex flex-col space-y-1">
									<p class="text-sm leading-none font-medium">{auth.user.username}</p>
								</div>
							</DropdownMenu.Label>
							<DropdownMenu.Separator />
							<DropdownMenu.Item onSelect={() => onOpenPassword?.()}>
								<KeyRound class="size-4" />
								修改登录密码
							</DropdownMenu.Item>
							<DropdownMenu.Separator />
							<DropdownMenu.Item variant="destructive" onSelect={() => onLogout?.()}>
								<LogOut class="size-4" />
								退出登录
							</DropdownMenu.Item>
						</DropdownMenu.Content>
					</DropdownMenu.Root>
				</Sidebar.MenuItem>
			</Sidebar.Menu>
		</Sidebar.Footer>
	{/if}

	<Sidebar.Rail />
</Sidebar.Root>

import {
	Boxes,
	Clock,
	Cpu,
	Gauge,
	LayoutDashboard,
	Network,
	Server
} from '@lucide/svelte';
import type { Component } from 'svelte';

export interface NavItem {
	title: string;
	url: string;
	icon: Component<{ class?: string }>;
	keywords: string;
}

export interface NavGroup {
	title?: string;
	url?: string;
	items: NavItem[];
}

export const NAV_GROUPS: NavGroup[] = [
	{
		items: [
			{
				title: '首页',
				url: '/',
				icon: LayoutDashboard,
				keywords: 'dashboard overview 首页 运行 总览 概览'
			}
		]
	},
	{
		title: '代理管理',
		url: '/proxies/node',
		items: [
			{
				title: '代理节点',
				url: '/proxies/node',
				icon: Server,
				keywords: 'proxy nodes 节点 代理 列表'
			},
			{
				title: '代理网段',
				url: '/proxies/cidrs',
				icon: Network,
				keywords: 'cidr probe 网段 扫描'
			},
			{
				title: '代理软件',
				url: '/proxies/apps',
				icon: Boxes,
				keywords: 'proxy apps software clash v2ray shadowsocks 端口 代理软件'
			},
			{
				title: '代理网址',
				url: '/proxies/urls',
				icon: Gauge,
				keywords: 'proxy url speed 代理 网址 测速 range'
			}
		]
	},
	{
		title: '调度管理',
		url: '/schedules/tasks',
		items: [
			{
				title: '调度任务',
				url: '/schedules/tasks',
				icon: Clock,
				keywords: 'schedule cron 定时 调度 任务'
			},
			{
				title: '运行函数',
				url: '/schedules/runners',
				icon: Cpu,
				keywords: 'schedule runner function 运行函数 执行器 任务函数'
			}
		]
	}
];

export function isNavActive(currentPath: string, url: string): boolean {
	if (url === '/') {
		return currentPath === '/';
	}
	return currentPath === url || currentPath.startsWith(`${url}/`);
}

export function resolveBreadcrumb(pathname: string): {
	group?: string;
	groupUrl?: string;
	title: string;
} {
	for (const group of NAV_GROUPS) {
		for (const item of group.items) {
			if (isNavActive(pathname, item.url)) {
				return { group: group.title, groupUrl: group.url, title: item.title };
			}
		}
	}
	return { title: '首页' };
}

<script lang="ts">
	import animeBanner from '#lib/assets/anime-radar.webp';
	import type { OverviewResponse } from '../types.js';
	import { formatSpeed } from '#lib/utils.js';

	interface Props {
		overview: OverviewResponse | null;
	}

	let { overview }: Props = $props();

	const uid = $props.id();

	const statusText = $derived.by(() => {
		if (!overview) return '正在连接巡检信号...';
		if (overview.available_nodes > 0) {
			const speed =
				overview.fastest_speed_kbps > 0 ? ` · 峰值 ${formatSpeed(overview.fastest_speed_kbps)}` : '';
			return `已捕获 ${overview.available_nodes} 个可用节点${speed}`;
		}
		if (overview.enabled_cidrs > 0) {
			return `正在巡检 ${overview.enabled_cidrs} 个代理网段...`;
		}
		return '还没有启用网段，快去配置吧 ~';
	});

	const hasAvailable = $derived((overview?.available_nodes ?? 0) > 0);
	const isScanning = $derived(!hasAvailable && (overview?.enabled_cidrs ?? 0) > 0);

	const petals = [
		{ x: 96, y: -24, scale: 0.95, cls: 'petal-1' },
		{ x: 248, y: -18, scale: 0.72, cls: 'petal-2' },
		{ x: 410, y: -28, scale: 1.05, cls: 'petal-3' },
		{ x: 560, y: -20, scale: 0.78, cls: 'petal-4' },
		{ x: 740, y: -24, scale: 0.85, cls: 'petal-5' },
		{ x: 885, y: -16, scale: 0.68, cls: 'petal-6' }
	];
</script>

<div
	class="radar-banner relative h-[280px] overflow-hidden rounded-xl border bg-card shadow-xs sm:h-[360px] lg:h-[440px] xl:h-[480px]"
>
	<!-- 日式动漫美女主视觉插画 -->
	<img
		src={animeBanner}
		alt="日式动漫代理巡检插画"
		class="banner-image h-full w-full select-none object-cover object-[72%_12%] dark:brightness-[0.88] dark:contrast-[1.06]"
		draggable="false"
	/>

	<!-- 柔和边缘过渡渐变（兼顾亮/暗主题与左下角状态可读性） -->
	<div
		class="pointer-events-none absolute inset-0 bg-gradient-to-r from-sky-950/20 via-transparent to-transparent dark:from-slate-950/55 dark:via-slate-950/15 dark:to-slate-950/20"
	></div>
	<div
		class="pointer-events-none absolute inset-0 bg-gradient-to-t from-slate-950/35 via-transparent to-transparent dark:from-slate-950/60"
	></div>

	<!-- 动态 SVG 氛围层：旋转雷达光弧、飘落樱花、动漫星芒 -->
	<svg
		viewBox="0 0 960 400"
		preserveAspectRatio="xMidYMid slice"
		class="pointer-events-none absolute inset-0 h-full w-full select-none"
		aria-hidden="true"
	>
		<defs>
			<linearGradient id="sakura-{uid}" x1="0%" y1="0%" x2="100%" y2="100%">
				<stop offset="0%" stop-color="#ffe4ee" />
				<stop offset="100%" stop-color="#f9a8d4" />
			</linearGradient>
			<linearGradient id="arc-{uid}" x1="0%" y1="0%" x2="100%" y2="100%">
				<stop offset="0%" stop-color="#34d399" stop-opacity="0.7" />
				<stop offset="100%" stop-color="#38bdf8" stop-opacity="0" />
			</linearGradient>
		</defs>

		<!-- 左侧天空叠加轻盈旋转雷达扫描光环 -->
		<g transform="translate(285, 200)">
			<circle
				r="74"
				fill="none"
				stroke="#67e8f9"
				stroke-width="1.2"
				stroke-dasharray="4 8"
				opacity="0.45"
				class="ring-spin-ccw"
			/>
			<circle
				r="118"
				fill="none"
				stroke="url(#arc-{uid})"
				stroke-width="2"
				stroke-dasharray="90 280"
				stroke-linecap="round"
				class="ring-spin-cw"
			/>
			<circle
				r="42"
				fill="none"
				stroke="#34d399"
				stroke-width="1.5"
				class="radar-ripple"
			/>
		</g>

		<!-- 动漫星芒闪烁 -->
		<g transform="translate(112, 74)">
			<g class="twinkle-1">
				<path d="M 0 -9 Q 1 -1 9 0 Q 1 1 0 9 Q -1 1 -9 0 Q -1 -1 0 -9 Z" fill="#fef08a" />
			</g>
		</g>
		<g transform="translate(415, 86) scale(0.75)">
			<g class="twinkle-2">
				<path d="M 0 -9 Q 1 -1 9 0 Q 1 1 0 9 Q -1 1 -9 0 Q -1 -1 0 -9 Z" fill="#a7f3d0" />
			</g>
		</g>
		<g transform="translate(198, 290) scale(0.65)">
			<g class="twinkle-3">
				<path d="M 0 -9 Q 1 -1 9 0 Q 1 1 0 9 Q -1 1 -9 0 Q -1 -1 0 -9 Z" fill="#bae6fd" />
			</g>
		</g>
		<g transform="translate(908, 66) scale(0.8)">
			<g class="twinkle-2">
				<path d="M 0 -9 Q 1 -1 9 0 Q 1 1 0 9 Q -1 1 -9 0 Q -1 -1 0 -9 Z" fill="#fbcfe8" />
			</g>
		</g>

		<!-- 飘落樱花花瓣 -->
		{#each petals as petal, i (i)}
			<g transform="translate({petal.x}, {petal.y}) scale({petal.scale})">
				<g class={petal.cls}>
					<path
						d="M 0 0 C 6 -8, 16 -6, 15 4 C 14 11, 6 15, 0 11 C -6 15, -12 9, -10 2 C -9 -4, -3 -6, 0 0 Z"
						fill="url(#sakura-{uid})"
						opacity="0.82"
					/>
				</g>
			</g>
		{/each}
	</svg>

	<!-- 左下角毛玻璃实时巡检状态浮层 -->
	<div class="absolute right-4 bottom-4 left-4 z-10 sm:right-auto sm:bottom-6 sm:left-6 sm:max-w-md">
		<div
			class="inline-flex max-w-full flex-col gap-2 rounded-xl border border-white/55 bg-white/75 px-4 py-3 shadow-sm backdrop-blur-md dark:border-white/15 dark:bg-slate-950/65"
		>
			<div class="flex items-center gap-2.5">
				<span class="relative flex size-2.5 shrink-0">
					<span
						class="absolute inline-flex h-full w-full animate-ping rounded-full opacity-75 {hasAvailable
							? 'bg-emerald-400'
							: isScanning
								? 'bg-sky-400'
								: 'bg-amber-400'}"
					></span>
					<span
						class="relative inline-flex size-2.5 rounded-full {hasAvailable
							? 'bg-emerald-500'
							: isScanning
								? 'bg-sky-500'
								: 'bg-amber-500'}"
					></span>
				</span>
				<span class="truncate text-sm font-medium text-slate-900 dark:text-slate-100">
					{statusText}
				</span>
			</div>

			<div class="flex items-center gap-2 text-[11px] font-medium text-slate-600 dark:text-slate-300">
				<span
					class="rounded-full bg-emerald-500/15 px-2 py-0.5 font-mono text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300"
				>
					HTTP
				</span>
				<span
					class="rounded-full bg-sky-500/15 px-2 py-0.5 font-mono text-sky-700 dark:bg-sky-400/15 dark:text-sky-300"
				>
					SOCKS5
				</span>
				<span class="text-slate-500 dark:text-slate-400">自动巡检中</span>
			</div>
		</div>
	</div>
</div>

<style>
	.banner-image {
		animation: gentleBreath 18s ease-in-out infinite alternate;
	}
	.ring-spin-cw {
		animation: spinCw 16s linear infinite;
	}
	.ring-spin-ccw {
		animation: spinCcw 24s linear infinite;
	}
	.radar-ripple {
		animation: radarRipple 4.2s ease-out infinite;
	}

	.twinkle-1 {
		animation: twinkle 2.8s ease-in-out infinite;
	}
	.twinkle-2 {
		animation: twinkle 3.4s ease-in-out 0.9s infinite;
	}
	.twinkle-3 {
		animation: twinkle 2.6s ease-in-out 1.6s infinite;
	}

	.petal-1 {
		animation: sakuraFallA 10s linear infinite;
	}
	.petal-2 {
		animation: sakuraFallB 12.5s linear -3.5s infinite;
	}
	.petal-3 {
		animation: sakuraFallA 11s linear -6s infinite;
	}
	.petal-4 {
		animation: sakuraFallB 9.5s linear -1.8s infinite;
	}
	.petal-5 {
		animation: sakuraFallA 13s linear -8s infinite;
	}
	.petal-6 {
		animation: sakuraFallB 10.8s linear -4.5s infinite;
	}

	@keyframes gentleBreath {
		0% {
			transform: scale(1);
		}
		100% {
			transform: scale(1.03);
		}
	}

	@keyframes spinCw {
		to {
			transform: rotate(360deg);
		}
	}

	@keyframes spinCcw {
		to {
			transform: rotate(-360deg);
		}
	}

	@keyframes radarRipple {
		0% {
			transform: scale(0.75);
			opacity: 0.65;
		}
		100% {
			transform: scale(3.4);
			opacity: 0;
		}
	}

	@keyframes twinkle {
		0%,
		100% {
			opacity: 0.25;
			transform: scale(0.8);
		}
		50% {
			opacity: 1;
			transform: scale(1.1);
		}
	}

	@keyframes sakuraFallA {
		0% {
			transform: translate(0px, 0px) rotate(0deg);
			opacity: 0;
		}
		12% {
			opacity: 0.85;
		}
		50% {
			transform: translate(-55px, 215px) rotate(140deg);
			opacity: 0.8;
		}
		88% {
			opacity: 0.65;
		}
		100% {
			transform: translate(-110px, 440px) rotate(290deg);
			opacity: 0;
		}
	}

	@keyframes sakuraFallB {
		0% {
			transform: translate(0px, 0px) rotate(20deg);
			opacity: 0;
		}
		12% {
			opacity: 0.8;
		}
		50% {
			transform: translate(-80px, 220px) rotate(-130deg);
			opacity: 0.75;
		}
		88% {
			opacity: 0.55;
		}
		100% {
			transform: translate(-145px, 440px) rotate(-270deg);
			opacity: 0;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.radar-banner * {
			animation: none !important;
		}
	}
</style>

/**
 * 当 `enabled()` 为 `true` 时按 `intervalMs` 定时轮询 `callback`；
 * 自动防并发重叠、隐藏标签页暂停、重新切回前台立即刷新并在销毁时清理定时器。
 */
export function useVisibilityPoll(
	enabled: () => boolean,
	callback: () => Promise<void>,
	intervalMs: number
): void {
	$effect(() => {
		if (!enabled()) return;

		let active = true;
		let inFlight = false;
		let timer: ReturnType<typeof setTimeout> | undefined;

		const schedule = () => {
			clearTimeout(timer);
			if (active && !inFlight && !document.hidden) {
				timer = setTimeout(poll, intervalMs);
			}
		};

		async function poll() {
			if (!active || inFlight || document.hidden) return;
			inFlight = true;
			try {
				await callback();
			} finally {
				inFlight = false;
				schedule();
			}
		}

		const onVisibility = () => (document.hidden ? clearTimeout(timer) : void poll());
		document.addEventListener('visibilitychange', onVisibility);
		schedule();

		return () => {
			active = false;
			clearTimeout(timer);
			document.removeEventListener('visibilitychange', onVisibility);
		};
	});
}

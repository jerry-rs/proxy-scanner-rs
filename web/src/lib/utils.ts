export { cn } from "cn";

export const SELECT_CLASS =
	"border-input bg-background text-foreground focus-visible:border-ring focus-visible:ring-ring/40 flex h-9 w-full rounded-md border px-3 py-1 text-sm shadow-xs outline-none focus-visible:ring-2";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChild<T> = T extends { child?: any } ? Omit<T, "child"> : T;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChildren<T> = T extends { children?: any } ? Omit<T, "children"> : T;
export type WithoutChildrenOrChild<T> = WithoutChildren<WithoutChild<T>>;
export type WithElementRef<T, U extends HTMLElement = HTMLElement> = T & { ref?: U | null };

export function formatTimestamp(iso: string | null | undefined): string {
	if (!iso) return "—";
	const date = new Date(iso);
	if (Number.isNaN(date.getTime())) return iso;
	return date.toLocaleString("zh-CN", {
		year: "numeric",
		month: "2-digit",
		day: "2-digit",
		hour: "2-digit",
		minute: "2-digit",
		second: "2-digit",
		hour12: false
	});
}

export function formatSpeed(kbps: number): string {
	if (!Number.isFinite(kbps) || kbps <= 0) return "0 KB/s";
	if (kbps >= 1024) {
		return `${(kbps / 1024).toFixed(2)} MB/s`;
	}
	return `${kbps.toFixed(1)} KB/s`;
}

export function latencyTone(ms: number | null | undefined): string {
	if (ms === null || ms === undefined) return "text-muted-foreground";
	if (ms <= 250) return "text-emerald-600 font-medium dark:text-emerald-400";
	if (ms <= 800) return "text-amber-600 font-medium dark:text-amber-400";
	return "text-destructive font-medium";
}

export function formatDurationSecs(secs: number): string {
	if (secs < 60) return `${secs} 秒`;
	if (secs < 3600) {
		const mins = Math.floor(secs / 60);
		const rem = secs % 60;
		return rem === 0 ? `${mins} 分钟` : `${mins} 分 ${rem} 秒`;
	}
	const hours = Math.floor(secs / 3600);
	const mins = Math.floor((secs % 3600) / 60);
	return mins === 0 ? `${hours} 小时` : `${hours} 小时 ${mins} 分`;
}

export function parsePositiveInt(value: string | number | null | undefined): number | null {
	if (typeof value === "number") {
		return Number.isSafeInteger(value) && value > 0 ? value : null;
	}
	const raw = String(value ?? "").trim();
	if (!/^\d+$/.test(raw)) return null;
	const parsed = Number.parseInt(raw, 10);
	return Number.isSafeInteger(parsed) && parsed > 0 ? parsed : null;
}

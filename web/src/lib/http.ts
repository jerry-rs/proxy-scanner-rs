import { goto } from '$app/navigation';
import { toast } from 'svelte-sonner';
import { buildLoginRedirectUrl } from '#lib/features/auth/guard.js';
import { auth } from '#lib/features/auth/state.svelte.js';

let authRedirectInFlight: Promise<void> | null = null;

/** 统一去重的登录页跳转，防止并发 401 或主动登出与布局守卫产生重复 `goto` 竞态。 */
export function redirectToLogin(target?: string): Promise<void> {
	if (!authRedirectInFlight) {
		const resolved =
			target ??
			(typeof window !== 'undefined'
				? buildLoginRedirectUrl(new URL(window.location.href))
				: '/login');
		authRedirectInFlight = goto(resolved, { replaceState: true }).finally(() => {
			authRedirectInFlight = null;
		});
	}
	return authRedirectInFlight;
}

export class ApiError extends Error {
	readonly status: number;
	readonly code: string;

	constructor(status: number, code: string, message: string) {
		super(message);
		this.name = 'ApiError';
		this.status = status;
		this.code = code;
	}
}

interface ErrorEnvelope {
	error?: {
		code?: string;
		message?: string;
	};
}

export interface RequestOptions extends Omit<RequestInit, 'body'> {
	body?: unknown;
	skipAuthRedirect?: boolean;
}

export async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
	const { body, headers: extraHeaders, skipAuthRedirect = false, ...rest } = options;
	const headers = new Headers(extraHeaders);

	if (body !== undefined && !headers.has('Content-Type')) {
		headers.set('Content-Type', 'application/json');
	}

	if (auth.token && !headers.has('Authorization')) {
		headers.set('Authorization', `Bearer ${auth.token}`);
	}

	const response = await fetch(`/api/v1${path}`, {
		...rest,
		headers,
		body: body !== undefined ? JSON.stringify(body) : undefined
	});

	if (response.status === 401 && !skipAuthRedirect) {
		const redirect = redirectToLogin();
		auth.logout();
		await redirect;
		throw new ApiError(401, 'UNAUTHORIZED', '登录状态已过期，请重新登录');
	}

	if (response.status === 204) {
		return undefined as T;
	}

	const text = await response.text();
	let data: unknown = null;
	if (text.length > 0) {
		try {
			data = JSON.parse(text);
		} catch {
			data = null;
		}
	}

	if (!response.ok) {
		const envelope = (data ?? {}) as ErrorEnvelope;
		const code = envelope.error?.code ?? `HTTP_${response.status}`;
		const message = envelope.error?.message ?? `请求失败 (${response.status})`;
		throw new ApiError(response.status, code, message);
	}

	return data as T;
}

/** 统一弹出接口错误提示，自动静默 401（已由 `request` 统一跳转登录页）。 */
export function toastApiError(err: unknown, fallback: string, prefix?: string): void {
	if (err instanceof ApiError) {
		if (err.status === 401) return;
		toast.error(prefix ? `${prefix}: ${err.message}` : err.message);
		return;
	}
	toast.error(fallback);
}

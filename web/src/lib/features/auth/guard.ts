import { auth, type User } from './state.svelte.js';

const PUBLIC_AUTH_PATHS = new Set(['/login', '/signup']);

let inflightToken: string | null = null;
let inflightVerify: Promise<boolean> | null = null;

export function normalizePathname(pathname: string): string {
	const trimmed = pathname.replace(/\/+$/, '');
	return trimmed.length > 0 ? trimmed : '/';
}

export function isPublicAuthPath(pathname: string): boolean {
	return PUBLIC_AUTH_PATHS.has(normalizePathname(pathname));
}

/// 校验登录成功后的回跳路径，防止开放重定向或回到登录/注册页死循环。
export function sanitizeRedirectTarget(raw: string | null | undefined, fallback = '/'): string {
	if (!raw) return fallback;
	const trimmed = raw.trim();
	if (!trimmed.startsWith('/') || trimmed.startsWith('//')) {
		return fallback;
	}
	const pathname = trimmed.split(/[?#]/, 1)[0] ?? '/';
	if (isPublicAuthPath(pathname)) {
		return fallback;
	}
	return trimmed;
}

export function buildLoginRedirectUrl(url: Pick<URL, 'pathname' | 'search'>): string {
	const normalized = normalizePathname(url.pathname);
	if (normalized === '/' || isPublicAuthPath(normalized)) {
		return '/login';
	}
	const target = `${normalized}${url.search}`;
	return `/login?redirect=${encodeURIComponent(target)}`;
}

/// 真实服务端鉴权校验：
/// 1. 同步 localStorage 中的 Token；无 Token 直接返回 false；
/// 2. 已对当前 Token 完成服务端校验则直接放行；
/// 3. 否则携带 Bearer Token 请求 `GET /api/v1/auth/me` 校验签名、过期时间与账号启用状态；
/// 4. 收到 401 时立即清理本地失效 Token 并返回 false。
export async function ensureAuthenticatedSession(
	fetcher: typeof fetch = globalThis.fetch
): Promise<boolean> {
	auth.syncFromStorage();
	const token = auth.token;
	if (!token) {
		return false;
	}

	if (auth.isVerified) {
		return true;
	}

	if (inflightVerify && inflightToken === token) {
		return inflightVerify;
	}

	inflightToken = token;
	auth.loadingUser = true;

	const verifyPromise = (async () => {
		try {
			const response = await fetcher('/api/v1/auth/me', {
				headers: {
					Authorization: `Bearer ${token}`
				}
			});

			if (response.status === 401) {
				if (auth.token === token) {
					auth.logout();
				}
				return false;
			}

			if (!response.ok) {
				return false;
			}

			const user = (await response.json()) as User;
			auth.setUser(user, token);
			return auth.isVerified;
		} catch {
			return false;
		} finally {
			auth.loadingUser = false;
			if (inflightToken === token) {
				inflightToken = null;
				inflightVerify = null;
			}
		}
	})();

	inflightVerify = verifyPromise;
	return verifyPromise;
}

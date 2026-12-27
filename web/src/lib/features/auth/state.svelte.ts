import type { User } from './types.js';

export type { User };

export const TOKEN_STORAGE_KEY = 'proxy_scanner_access_token';

function readStoredToken(): string | null {
	if (typeof localStorage === 'undefined') return null;
	try {
		const raw = localStorage.getItem(TOKEN_STORAGE_KEY);
		return raw && raw.trim().length > 0 ? raw.trim() : null;
	} catch {
		return null;
	}
}

function writeStoredToken(token: string | null): void {
	if (typeof localStorage === 'undefined') return;
	try {
		if (token) {
			localStorage.setItem(TOKEN_STORAGE_KEY, token);
		} else {
			localStorage.removeItem(TOKEN_STORAGE_KEY);
		}
	} catch {
		// 忽略隐身模式等存储异常
	}
}

class AuthState {
	token = $state<string | null>(readStoredToken());
	user = $state<User | null>(null);
	verifiedToken = $state<string | null>(null);
	loadingUser = $state<boolean>(false);

	readonly isAuthenticated = $derived(this.token !== null && this.token.length > 0);
	readonly isVerified = $derived(
		this.token !== null &&
			this.token.length > 0 &&
			this.user !== null &&
			this.verifiedToken === this.token
	);

	syncFromStorage(): void {
		const stored = readStoredToken();
		if (stored !== this.token) {
			this.token = stored;
			this.user = null;
			this.verifiedToken = null;
		}
	}

	setToken(token: string): void {
		const normalized = token.trim();
		if (this.verifiedToken !== normalized) {
			this.user = null;
			this.verifiedToken = null;
		}
		this.token = normalized;
		writeStoredToken(normalized);
	}

	setUser(user: User, forToken: string | null = this.token): void {
		if (forToken && this.token === forToken) {
			this.user = user;
			this.verifiedToken = forToken;
		}
	}

	logout(): void {
		this.token = null;
		this.user = null;
		this.verifiedToken = null;
		this.loadingUser = false;
		writeStoredToken(null);
	}
}

export const auth = new AuthState();

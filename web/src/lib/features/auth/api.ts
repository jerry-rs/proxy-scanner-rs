import { request } from '#lib/http.js';
import type { AuthConfigResponse, User, LoginResponse } from './types.js';

export type { AuthConfigResponse, LoginResponse };

export const authApi = {
	config(): Promise<AuthConfigResponse> {
		return request<AuthConfigResponse>('/auth/config', {
			skipAuthRedirect: true
		});
	},

	login(username: string, password: string): Promise<LoginResponse> {
		return request<LoginResponse>('/auth/login', {
			method: 'POST',
			body: { username, password },
			skipAuthRedirect: true
		});
	},

	register(username: string, password: string): Promise<LoginResponse> {
		return request<LoginResponse>('/auth/register', {
			method: 'POST',
			body: { username, password },
			skipAuthRedirect: true
		});
	},

	me(options?: { skipAuthRedirect?: boolean }): Promise<User> {
		return request<User>('/auth/me', {
			skipAuthRedirect: options?.skipAuthRedirect
		});
	},

	changePassword(current_password: string, new_password: string): Promise<void> {
		return request<void>('/auth/password', {
			method: 'POST',
			body: { current_password, new_password }
		});
	}
};

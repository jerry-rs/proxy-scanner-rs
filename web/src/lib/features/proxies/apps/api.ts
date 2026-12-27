import { request } from '#lib/http.js';
import type {
	CreateProxyAppInput,
	ProxyApp,
	ProxyAppListResponse,
	UpdateProxyAppInput
} from './types.js';

export const appsApi = {
	list(): Promise<ProxyAppListResponse> {
		return request<ProxyAppListResponse>('/proxy-apps');
	},

	create(input: CreateProxyAppInput): Promise<ProxyApp> {
		return request<ProxyApp>('/proxy-apps', {
			method: 'POST',
			body: input
		});
	},

	update(id: number, input: UpdateProxyAppInput): Promise<ProxyApp> {
		return request<ProxyApp>(`/proxy-apps/${id}`, {
			method: 'PATCH',
			body: input
		});
	},

	remove(id: number): Promise<void> {
		return request<void>(`/proxy-apps/${id}`, {
			method: 'DELETE'
		});
	}
};

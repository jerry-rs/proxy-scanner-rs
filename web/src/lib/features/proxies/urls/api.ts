import { request } from '#lib/http.js';
import type {
	CreateProxyUrlInput,
	ProxyUrl,
	ProxyUrlListResponse,
	UpdateProxyUrlInput
} from './types.js';

export const urlsApi = {
	list(): Promise<ProxyUrlListResponse> {
		return request<ProxyUrlListResponse>('/proxy-urls');
	},

	create(input: CreateProxyUrlInput): Promise<ProxyUrl> {
		return request<ProxyUrl>('/proxy-urls', {
			method: 'POST',
			body: input
		});
	},

	update(id: number, input: UpdateProxyUrlInput): Promise<ProxyUrl> {
		return request<ProxyUrl>(`/proxy-urls/${id}`, {
			method: 'PATCH',
			body: input
		});
	},

	remove(id: number): Promise<void> {
		return request<void>(`/proxy-urls/${id}`, {
			method: 'DELETE'
		});
	}
};

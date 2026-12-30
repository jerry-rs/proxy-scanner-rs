import { request } from '#lib/http.js';
import type { ProxyNodeFilter, ProxyNodeListResponse } from './types.js';

export const nodeApi = {
	list(filter: ProxyNodeFilter = {}): Promise<ProxyNodeListResponse> {
		const params = new URLSearchParams();
		if (filter.url_id && filter.url_id > 0) params.set('url_id', String(filter.url_id));
		if (filter.available) params.set('available', filter.available);
		if (filter.protocol) params.set('protocol', filter.protocol);
		if (filter.offset !== undefined && filter.offset > 0) {
			params.set('offset', String(filter.offset));
		}
		if (filter.limit && filter.limit > 0) params.set('limit', String(filter.limit));
		const qs = params.toString();
		return request<ProxyNodeListResponse>(`/proxy-nodes${qs ? `?${qs}` : ''}`);
	},

	remove(id: number): Promise<void> {
		return request<void>(`/proxy-nodes/${id}`, {
			method: 'DELETE'
		});
	}
};

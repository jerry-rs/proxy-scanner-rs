import { request } from '#lib/http.js';
import type {
	CreateProxyCidrInput,
	ProxyCidr,
	ProxyCidrListResponse,
	UpdateProxyCidrInput
} from './types.js';

export const cidrsApi = {
	list(): Promise<ProxyCidrListResponse> {
		return request<ProxyCidrListResponse>('/proxy-cidrs');
	},

	create(input: CreateProxyCidrInput): Promise<ProxyCidr> {
		return request<ProxyCidr>('/proxy-cidrs', {
			method: 'POST',
			body: input
		});
	},

	update(id: number, input: UpdateProxyCidrInput): Promise<ProxyCidr> {
		return request<ProxyCidr>(`/proxy-cidrs/${id}`, {
			method: 'PATCH',
			body: input
		});
	},

	remove(id: number): Promise<void> {
		return request<void>(`/proxy-cidrs/${id}`, {
			method: 'DELETE'
		});
	}
};

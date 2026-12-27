import { request } from '#lib/http.js';
import type { OverviewResponse } from './types.js';

export const overviewApi = {
	get(): Promise<OverviewResponse> {
		return request<OverviewResponse>('/overview');
	}
};

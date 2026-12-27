export interface ProxyUrl {
	id: number;
	name: string;
	description: string;
	url: string;
	range_bytes: string | null;
	timeout_secs: number;
	enabled: boolean;
}

export interface ProxyUrlListResponse {
	total: number;
	items: ProxyUrl[];
}

export interface CreateProxyUrlInput {
	name: string;
	description?: string;
	url: string;
	range_bytes?: string | null;
	timeout_secs?: number;
	enabled?: boolean;
}

export interface UpdateProxyUrlInput {
	name?: string;
	description?: string;
	url?: string;
	range_bytes?: string | null;
	timeout_secs?: number;
	enabled?: boolean;
}

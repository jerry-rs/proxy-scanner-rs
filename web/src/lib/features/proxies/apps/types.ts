export interface ProxyApp {
	id: number;
	name: string;
	description: string;
	ports: number[];
	enabled: boolean;
}

export interface ProxyAppListResponse {
	total: number;
	items: ProxyApp[];
}

export interface CreateProxyAppInput {
	name: string;
	description?: string;
	ports: number[];
	enabled?: boolean;
}

export interface UpdateProxyAppInput {
	name?: string;
	description?: string;
	ports?: number[];
	enabled?: boolean;
}

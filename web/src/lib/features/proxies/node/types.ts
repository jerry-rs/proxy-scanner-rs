export type ProxyProtocol = 'http' | 'socks5';

export interface ProxyNode {
	id: number;
	url_id: number | null;
	url_name: string | null;
	proxy_url: string;
	ip: string;
	protocol: ProxyProtocol;
	is_available: boolean;
	speed_kbps: number;
	latency_ms: number | null;
	last_checked_at: string | null;
	created_at: string;
}

export interface ProxyNodeListResponse {
	total: number;
	items: ProxyNode[];
}

export interface ProxyNodeFilter {
	url_id?: number;
	available?: 'true' | 'false' | 'all';
	protocol?: ProxyProtocol;
	offset?: number;
	limit?: number;
}

export interface ProxyCidr {
	id: number;
	cidr: string;
	enabled: boolean;
	rescan_delay_secs: number;
	last_completed_at: string | null;
	is_scanning: boolean;
}

export interface ProxyCidrListResponse {
	total: number;
	items: ProxyCidr[];
}

export interface CreateProxyCidrInput {
	cidr: string;
	enabled?: boolean;
	rescan_delay_secs: number;
}

export interface UpdateProxyCidrInput {
	cidr?: string;
	enabled?: boolean;
	rescan_delay_secs?: number;
}

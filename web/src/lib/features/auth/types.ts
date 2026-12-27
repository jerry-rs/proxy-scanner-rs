export interface AuthConfigResponse {
	allow_registration: boolean;
}

export interface User {
	id: number;
	username: string;
	is_active: boolean;
	created_at: string;
}

export interface LoginResponse {
	access_token: string;
	token_type: string;
	expires_in: number;
}

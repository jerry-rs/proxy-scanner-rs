import { redirect } from '@sveltejs/kit';
import {
	buildLoginRedirectUrl,
	ensureAuthenticatedSession
} from '#lib/features/auth/index.js';
import type { LayoutLoad } from './$types';

export const load: LayoutLoad = async ({ url, fetch }) => {
	const authenticated = await ensureAuthenticatedSession(fetch);
	if (!authenticated) {
		throw redirect(302, buildLoginRedirectUrl(url));
	}
	return { authenticated };
};

import { redirect } from '@sveltejs/kit';
import { ensureAuthenticatedSession, sanitizeRedirectTarget } from '#lib/features/auth/index.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url, fetch }) => {
	const authenticated = await ensureAuthenticatedSession(fetch);
	if (authenticated) {
		throw redirect(302, sanitizeRedirectTarget(url.searchParams.get('redirect')));
	}
	return {};
};

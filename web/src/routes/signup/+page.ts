import { redirect } from '@sveltejs/kit';
import { ensureAuthenticatedSession } from '#lib/features/auth/index.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ fetch }) => {
	const authenticated = await ensureAuthenticatedSession(fetch);
	if (authenticated) {
		throw redirect(302, '/');
	}
	return {};
};

import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig, loadEnv } from 'vite';

export default defineConfig(({ mode }) => {
	const env = loadEnv(mode, '.', '');

	return {
		plugins: [
			tailwindcss(),
			sveltekit({
				compilerOptions: {
					// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
					runes: ({ filename }) =>
						filename.split(/[/\\]/).includes('node_modules') ? undefined : true
				},

				adapter: adapter({
					pages: 'build',
					assets: 'build',
					fallback: 'index.html'
				})
			})
		],
		server: {
			proxy: {
				'/api': {
					target: env.VITE_API_PROXY_TARGET || 'http://127.0.0.1:8080',
					changeOrigin: true
				}
			}
		}
	};
});

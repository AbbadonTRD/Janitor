import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

// `--mode setup` builds the page of the installer, `--mode fixture` both for the tests.
export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  build: {
    rolldownOptions: { input: mode === 'setup' ? 'setup.html' : mode === 'fixture' ? ['index.html', 'setup.html'] : 'index.html' },
    target: 'es2023', modulePreload: false, assetsInlineLimit: 0,
  },
  test: { include: ['src/**/*.test.ts'], passWithNoTests: true },
}));

import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // WebView2 is evergreen, so nothing needs to be down-levelled.
  build: { target: 'esnext', modulePreload: false },
});

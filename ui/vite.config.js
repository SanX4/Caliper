import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

/** Nothing hovers on a phone: there, `:hover` would hold on to what was touched
    last. What shows under a pointer shows under the finger instead. */
const noHover = {
  name: 'no-hover',
  generateBundle(_, files) {
    for (const file of Object.values(files)) if (file.fileName.endsWith('.css')) file.source = String(file.source).replaceAll(':hover', ':active');
  },
};

export default defineConfig(({ mode }) => ({
  plugins: [svelte(), mode === 'phone' && noHover],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // WebView2 is evergreen, so nothing needs to be down-levelled.
  build: { target: 'esnext', modulePreload: false },
}));

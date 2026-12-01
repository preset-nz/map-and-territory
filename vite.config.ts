import path from 'node:path';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig, searchForWorkspaceRoot } from 'vite';

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [tailwindcss(), react()],

  resolve: {
    alias: {
      '@': path.resolve(import.meta.dirname, './src'),
    },
    // @preset.nz packages ship unbuilt TypeScript. Pin the shared runtime to
    // this app's copy, so a second React never reaches the window.
    dedupe: [
      'react',
      'react-dom',
      '@tauri-apps/api',
      '@preset.nz/ux-kit',
      '@preset.nz/app-kit',
      '@preset.nz/facets',
      '@preset.nz/pom',
    ],
  },

  // The render worker code-splits (plugin bootstrap), which needs ES output.
  worker: { format: 'es' },

  // The launch splash is its own page beside the app's.
  build: {
    rollupOptions: {
      input: { main: 'index.html', splash: 'splash.html' },
    },
  },

  // Keep Vite from obscuring Rust errors; Tauri expects a fixed port.
  clearScreen: false,
  server: {
    port: 1480,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1481 } : undefined,
    // The path-linked packages sit outside this project's root. Goes with the link.
    fs: {
      allow: [
        searchForWorkspaceRoot(process.cwd()),
        path.resolve(import.meta.dirname, '../../packages/main'),
      ],
    },
    watch: {
      // docs/ and crates/ change under `just examples` and `just docs`; neither is the webview's
      ignored: ['**/src-tauri/**', '**/docs/**', '**/crates/**', '**/target/**'],
    },
  },
});

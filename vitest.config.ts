/// <reference types="vitest" />

import react from '@vitejs/plugin-react';
import { resolve } from 'path';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  test: {
    globals: true,
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
    // Unit and integration tests, .ts and .tsx
    include: ['src/**/*.test.{ts,tsx}'],
    exclude: ['node_modules/**', 'dist/**'],
    coverage: {
      provider: 'v8',
      reporter: ['text', 'json', 'html'],
      include: ['src/**/*.{ts,tsx}'],
      exclude: [
        'node_modules/',
        'src/test/',
        '**/*.test.*',
        '**/*.spec.*',
        '**/*.stories.*',
        'public/**',
        'scripts/**',
      ],
      thresholds: {
        global: {
          branches: 80,
          functions: 80,
          lines: 80,
          statements: 80,
        },
      },
    },
    pool: 'threads',
    // ux-kit and app-kit are linked from packages/main (package.json), whose dependencies live in
    // that monorepo's own node_modules with their own React. Vite processes them (`inline`) so
    // `dedupe` applies, except for the CommonJS `use-sync-external-store` shim that base-ui
    // imports, aliased to this app's copy. Goes when the app is back on registry versions.
    alias: {
      'use-sync-external-store': resolve(
        import.meta.dirname,
        'node_modules/use-sync-external-store',
      ),
    },
    server: { deps: { inline: [/\/packages\/main\/node_modules\//] } },
  },
  resolve: {
    dedupe: ['react', 'react-dom', '@tauri-apps/api'],
    alias: {
      '@': resolve(import.meta.dirname, './src'),
    },
  },
});

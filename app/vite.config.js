import { defineConfig } from "vitest/config";
import { sveltekit } from "@sveltejs/kit/vite";
import adapter from "@sveltejs/adapter-static";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [
    sveltekit({
      // Tauri has no Node.js server to render on, so the app is a single-page one, which
      // adapter-static writes with a fallback page. Tauri loads `index.html`, and no page
      // is prerendered that the fallback would overwrite.
      // See https://svelte.dev/docs/kit/single-page-apps
      // and https://v2.tauri.app/start/frontend/sveltekit/
      adapter: adapter({ fallback: "index.html" }),
      // SvelteKit polls for a new deployment every hour by default: off, as nothing deploys
      // to a bundled app. It still reads its version file when the window gets the focus,
      // from the app itself and not the network: the `connect-src 'self'` of
      // `tauri.conf.json` allows that.
      version: { pollInterval: 0 },
    }),
  ],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },

  // Vitest: the front-end logic in plain TypeScript modules.
  test: {
    include: ["src/**/*.test.ts"],
    setupFiles: ["src/lib/i18n/vitest-setup.ts"],
  },
}));

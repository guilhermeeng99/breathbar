import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// Tauri expects a fixed port; see SPEC-0001 §3.3.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  envPrefix: ["VITE_", "TAURI_ENV_"],
  resolve: {
    alias: { "@": "/src" },
  },
  // Not the website's pages (SPEC-0028).
  optimizeDeps: { entries: ["index.html"] },
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/site/**"] },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}", "site/**/*.test.{ts,tsx}"],
    // `?raw` CSS imports (tokens.test.ts) need CSS processing on.
    css: { include: [/src\/.*\.css/] },
    clearMocks: true,
    restoreMocks: true,
  },
});

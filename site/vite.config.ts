import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import { pages } from "./build/pages";
import { BASE } from "./build/render";

const path = (relative: string) => decodeURIComponent(new URL(relative, import.meta.url).pathname);

// The website (SPEC-0028). Its own root and output; the app's build never sees it.
export default defineConfig({
  root: path("."),
  base: BASE,
  plugins: [pages(), react(), tailwindcss()],
  resolve: { alias: { "@": path("../src") } },
  server: { port: 1430, strictPort: true, fs: { allow: [path("..")] } },
  build: {
    outDir: path("./dist"),
    emptyOutDir: true,
    rollupOptions: { input: [path("./index.html"), path("./pt-BR/index.html"), path("./demo/index.html")] },
  },
});

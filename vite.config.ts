import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Porta 1420: porta fixa recomendada pelo Tauri 2 para o servidor de
// desenvolvimento do Vite (ver tauri.conf.json > build.devUrl).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: "TAURI_ENV_*",
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});

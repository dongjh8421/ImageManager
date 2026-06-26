import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri 期望固定端口，失败即退出，避免 dev 时端口漂移
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  // 产物输出到 tauri.conf.json 中 frontendDist 指定的 ../dist
  build: {
    outDir: "dist",
    target: "esnext",
  },
});

import { existsSync } from "node:fs";
import { resolve } from "node:path";
import { defineConfig } from "vite";

const root = resolve(import.meta.dirname, "src");
// 멀티 페이지(D13): 메인 창·설정 창. 아직 없는 html 은 빼고 넣는다.
const input = ["index.html", "settings.html"]
  .map((page) => resolve(root, page))
  .filter((page) => existsSync(page));

export default defineConfig({
  root,
  clearScreen: false,
  envPrefix: ["VITE_", "TAURI_"],
  server: { port: 1420, strictPort: true },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    rollupOptions: { input },
  },
});

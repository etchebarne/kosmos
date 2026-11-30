import { resolve } from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "electron-vite";

export default defineConfig({
  main: {
    build: {
      rollupOptions: {
        // The server ships inside the app and runs on Electron's Node runtime.
        input: { main: resolve("src/main/main.ts"), server: resolve("../server/src/main.ts") },
        // node-pty is native; it loads from node_modules at runtime instead of being bundled.
        external: ["bufferutil", "utf-8-validate", "node-pty"],
      },
    },
  },
  preload: {
    // Sandboxed preloads must be CommonJS.
    build: { rollupOptions: { output: { format: "cjs", entryFileNames: "[name].cjs" } } },
  },
  renderer: {
    root: "src/renderer",
    resolve: { alias: { "@": resolve("src/renderer") } },
    build: { rollupOptions: { input: resolve("src/renderer/index.html") } },
    plugins: [react(), tailwindcss()],
  },
});

// The browser build of the app (docs/web-build.md): the same front end, started from src/web/main.tsx,
// talking to the core compiled to WebAssembly. Built by scripts/build-web.sh after the wasm package
// exists in src/web/engine. Output goes to dist-web.
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  base: "./",
  clearScreen: false,
  build: { target: "es2022", outDir: "dist-web", emptyOutDir: true, rollupOptions: { input: "web.html" } },
  worker: { format: "es" },
});

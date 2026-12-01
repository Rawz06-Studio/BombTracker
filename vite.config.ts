import { defineConfig } from "vite";

// The web app lives in web/; the Tauri desktop shell loads the same build.
export default defineConfig({
  root: "web",
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
  },
  server: {
    // Fixed so that the desktop shell knows where to find the dev server.
    port: 5173,
    strictPort: true,
  },
});

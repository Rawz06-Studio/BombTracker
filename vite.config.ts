import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";
import { packs } from "./tools/vite-packs.ts";

const packsFolder = fileURLToPath(new URL("./packs", import.meta.url));

// The web app lives in web/; the Tauri desktop shell loads the same build.
export default defineConfig({
  root: "web",
  plugins: [tailwindcss(), packs(packsFolder)],
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
  },
  server: {
    // Fixed so that the desktop shell knows where to find the dev server.
    port: 5173,
    strictPort: true,
    // Rooms during development: run the server with `cargo run -p tracker-server`.
    proxy: {
      "/ws": { target: "ws://localhost:3000", ws: true },
    },
  },
});

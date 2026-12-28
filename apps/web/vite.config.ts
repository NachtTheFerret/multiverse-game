import { fileURLToPath } from "node:url";

import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Vite reads its configuration from a default export.
export default defineConfig({
  plugins: [react()],
  resolve: { alias: { "#src": fileURLToPath(new URL("src", import.meta.url)) } },
  // The server listens on this machine only: the page reaches it through this proxy.
  server: {
    port: 5173,
    strictPort: true,
    proxy: { "/ws": { target: "ws://127.0.0.1:4000", ws: true } },
  },
});

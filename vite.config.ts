import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Config Vite pour Tauri : port fixe (déclaré dans tauri.conf.json) et
// pas d'ouverture de navigateur, c'est Tauri qui affiche la page.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    // La WebView2 de Windows est récente (Chromium) : pas besoin de transpiler loin.
    target: "chrome120",
  },
});

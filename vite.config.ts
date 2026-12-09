import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
// @ts-expect-error node:fs n'a pas de types ici (pas de @types/node), comme `process`
import { realpathSync } from "node:fs";

// Lancé depuis une jonction (Documents\Tauri → C:\Dev\Tauri), l'optimiseur de
// dépendances calcule ses chemins relativement à process.cwd() alors qu'esbuild
// les écrit depuis le chemin réel : il ne retrouve plus ses sorties et plante
// (« Cannot read properties of undefined (reading 'imports') »).
// @ts-expect-error process is a nodejs global
process.chdir(realpathSync.native(process.cwd()));

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

// L'identité de cette construction. Elle est écrite dans le code
// (`__CONSTRUCTION__`) **et** à côté (`dist/construction.json`) : l'APK
// embarque la première, `scripts/copier-apk.mjs` recopie la seconde à côté de
// l'APK servi. L'app du téléphone compare les deux pour savoir s'il existe une
// version plus récente que la sienne.
const CONSTRUCTION = Date.now();

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [
    react(),
    tailwindcss(),
    {
      name: "construction",
      generateBundle() {
        this.emitFile({
          type: "asset",
          fileName: "construction.json",
          source: JSON.stringify({ construction: CONSTRUCTION }),
        });
      },
    },
  ],
  define: { __CONSTRUCTION__: JSON.stringify(CONSTRUCTION) },

  // Deux interfaces, deux pages : le bureau (`index.html`) et le client mobile
  // (`mobile.html`, `src/mobile/`), qui partagent les composants mais pas la
  // coquille. Chacune ne charge que ce qu'elle utilise.
  build: {
    rollupOptions: {
      input: { main: "index.html", mobile: "mobile.html" },
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**", "**/crates/**"],
    },
    // 4. En développement dans un navigateur, l'interface est servie par Vite
    // (rechargement à chaud) mais les données viennent de l'agent. On relaie
    // pour rester en même origine : le jeton n'a donc pas à traverser le CORS.
    proxy: {
      "/ipc": "http://127.0.0.1:47821",
      "/contexte": "http://127.0.0.1:47821",
      "/sante": "http://127.0.0.1:47821",
    },
  },
}));

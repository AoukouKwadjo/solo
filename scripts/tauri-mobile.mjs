// Lance la CLI Tauri sur l'app du téléphone (`src-mobile`) plutôt que sur la
// fenêtre du bureau (`src-tauri`) : le dépôt porte deux apps Tauri, et la CLI
// prendrait la première trouvée. `TAURI_APP_PATH` lui dit laquelle.
//
//   npm run mobile -- android init          (une fois, crée src-mobile/gen/android)
//   npm run mobile -- android dev           (sur un téléphone branché ou un émulateur)
//   npm run mobile -- android build --apk   (l'APK installable)
import { spawnSync } from "node:child_process";

// L'APK de débogage embarquait la bibliothèque Rust avec tous ses symboles :
// 110 Mo compressés, 228 Mo d'APK à télécharger par Tailscale. Sans eux, le code
// est le même. La cible Android a son propre dossier de compilation : le bureau
// n'est pas recompilé pour autant.
const sansSymboles = {
  CARGO_PROFILE_DEV_DEBUG: "0",
  CARGO_PROFILE_DEV_STRIP: "symbols",
};

const r = spawnSync("npx", ["tauri", ...process.argv.slice(2)], {
  stdio: "inherit",
  shell: true,
  env: { ...process.env, ...sansSymboles, TAURI_APP_PATH: "src-mobile" },
});
process.exit(r.status ?? 1);

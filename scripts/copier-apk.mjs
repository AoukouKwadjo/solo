// Dépose l'APK construit là où l'agent le sert au téléphone (« Mes appareils »
// › Installer l'app) : `<dossier de données>/mobile/solo.apk`, à côté de
// `solo.db`. Même emplacement que `solo-agent/src/emplacement.rs`.
import { copyFileSync, existsSync, mkdirSync, readdirSync, statSync } from "node:fs";
import { homedir, platform } from "node:os";
import { join } from "node:path";

const SORTIES = "src-mobile/gen/android/app/build/outputs/apk";

function apks(dossier) {
  return readdirSync(dossier, { withFileTypes: true }).flatMap((e) => {
    const chemin = join(dossier, e.name);
    if (e.isDirectory()) return apks(chemin);
    return e.name.endsWith(".apk") ? [chemin] : [];
  });
}

function dossierDonnees() {
  const base =
    platform() === "win32"
      ? process.env.APPDATA
      : platform() === "darwin"
        ? join(homedir(), "Library", "Application Support")
        : (process.env.XDG_DATA_HOME ?? join(homedir(), ".local", "share"));
  return join(base, "com.aaa.solo");
}

let trouves;
try {
  trouves = apks(SORTIES);
} catch {
  trouves = [];
}
if (trouves.length === 0) {
  console.error(`aucun APK sous ${SORTIES} : lance d'abord la construction`);
  process.exit(1);
}
// Le plus récent : celui que la construction vient de produire.
const apk = trouves.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
const cible = join(dossierDonnees(), "mobile");
mkdirSync(cible, { recursive: true });
copyFileSync(apk, join(cible, "solo.apk"));
console.log(`${apk} → ${join(cible, "solo.apk")}`);
// L'identité de l'interface que cet APK embarque : la construction Android a
// lancé `npm run build` juste avant, donc `dist/` est exactement ce qu'il
// contient. L'agent la donne au téléphone, qui la compare à la sienne.
if (existsSync("dist/construction.json")) {
  copyFileSync("dist/construction.json", join(cible, "solo.apk.json"));
} else {
  console.warn("dist/construction.json absent : le téléphone ne pourra pas savoir s'il est à jour");
}

// Prépare l'agent pour l'installateur.
//
// La fenêtre installée lance `solo-agent.exe` posé à côté d'elle
// (`src-tauri/src/agent.rs`). Tauri ne l'installe que s'il est déclaré en
// `externalBin` et présent sous le nom `binaries/solo-agent-<triple>[.exe]` —
// ce script l'y copie depuis `target/release/`. Sans lui, l'application
// installée ouvre une fenêtre qui n'a personne à qui parler (« Failed to fetch »).
//
// Utilisé par `npm run bundle`, jamais par `npm run tauri dev` : en dev, Tauri
// copierait cet agent de release par-dessus l'agent de debug.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const ext = process.platform === "win32" ? ".exe" : "";

const hote = execFileSync("rustc", ["-vV"], { encoding: "utf8" })
  .split("\n")
  .find((l) => l.startsWith("host:"))
  ?.slice("host:".length)
  .trim();
if (!hote) throw new Error("triple de la machine introuvable dans `rustc -vV`");

const source = join(racine, "target", "release", `solo-agent${ext}`);
if (!existsSync(source)) {
  throw new Error(`${source} absent : lance d'abord \`cargo build --release -p solo-agent\``);
}

const dossier = join(racine, "src-tauri", "binaries");
mkdirSync(dossier, { recursive: true });
const cible = join(dossier, `solo-agent-${hote}${ext}`);
copyFileSync(source, cible);
console.log(`agent prêt pour l'installateur : ${cible}`);

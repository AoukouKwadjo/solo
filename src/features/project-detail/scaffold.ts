// Une étape de **scaffold** décrite : ce qu'elle met en place, où, pourquoi.
//
// Ce que `/solo-lancement` déclare dans `script/scaffold.md` (`type`, `cree`,
// `ou`, `pourquoi`) passe toujours en premier. À défaut, on lit la **forme** de
// la commande — `mkdir agent`, `createdb … pife`, `composer require a b` — et
// rien d'autre : pas de devinette sur le sens. Une valeur lue ainsi est marquée
// `deduit`, pour que l'écran ne la présente pas comme une déclaration.
//
// Pur et déterministe : la même étape donne toujours la même description.

import type { Etape } from "./ScriptsProjet";

export type TypeScaffold = "outil" | "projet" | "dossier" | "dependance" | "config" | "base" | "autre";

export const TYPES_CONNUS: readonly TypeScaffold[] = [
  "outil",
  "projet",
  "dossier",
  "dependance",
  "config",
  "base",
];

export interface EtapeDecrite {
  etape: Etape;
  type: TypeScaffold;
  /** Ce qui apparaît : un dossier, une base, des paquets… */
  cree?: string;
  /** Où, relatif à la racine du projet — ou hors du projet (poste, service). */
  ou: string;
  pourquoi?: string;
  /** Les champs qui ne sont pas déclarés mais lus dans la commande. */
  deduit: { type: boolean; cree: boolean; ou: boolean };
}

/** Le libellé de l'emplacement « racine », et celui des outils du poste. */
export const RACINE = "racine du projet";
export const POSTE = "poste de travail";
export const SERVEUR_BD = "serveur de base de données";

function normaliserType(t: string): TypeScaffold {
  const s = t.toLowerCase().replace(/[éè]/g, "e");
  if (/^(outil|prerequis|toolchain)/.test(s)) return "outil";
  if (/^(projet|application|app)/.test(s)) return "projet";
  if (/^(dossier|repertoire)/.test(s)) return "dossier";
  if (/^(dependance|paquet|package)/.test(s)) return "dependance";
  if (/^(config|environnement|env)/.test(s)) return "config";
  if (/^(base|bd|db|donnees)/.test(s)) return "base";
  return "autre";
}

/** Les arguments d'une commande qui ne sont pas des options. */
function argsApres(cmd: string, apres: RegExp): string[] {
  const m = apres.exec(cmd);
  if (!m) return [];
  return cmd
    .slice(m.index + m[0].length)
    .split(/\s*(?:&&|\|\||;)\s*/)[0]
    .split(/\s+/)
    .filter((a) => a && !a.startsWith("-"))
    .map((a) => a.replace(/^["']|["']$/g, ""));
}

function typeDeLaCommande(e: Etape): TypeScaffold {
  const c = e.cmd.toLowerCase();
  if (/^\s*echo\b/.test(c) && e.check) return "outil";
  if (/createdb|create database/.test(c)) return "base";
  if (/\.env\b/.test(c)) return "config";
  if (/^\s*(mkdir|md)\s/.test(c)) return "dossier";
  if (/\bglobal (require|add)\b|\binstall -g\b/.test(c)) return "outil";
  if (/\b(new|create-project|create|init)\b/.test(c)) return "projet";
  if (/\b(require|install|add|get)\b/.test(c)) return "dependance";
  if (/\bmigrate\b|\bseed\b/.test(c)) return "base";
  if (e.check) return "outil";
  return "autre";
}

function creeDeLaCommande(e: Etape, type: TypeScaffold): string | undefined {
  const c = e.cmd;
  const dernier = (args: string[]) => args[args.length - 1];
  switch (type) {
    case "dossier": {
      const d = dernier(argsApres(c, /\b(mkdir|md)\s/i));
      return d ? `${d}/` : undefined;
    }
    case "projet": {
      // `go mod init x` crée un fichier de module, pas un dossier `x/`.
      const mod = /\bmod init\s+(\S+)/i.exec(c);
      if (mod) return `go.mod (${mod[1]})`;
      const d = dernier(argsApres(c, /\b(new|create-project|create|init)\s/i));
      return d ? `${d}/` : undefined;
    }
    case "base": {
      if (/\bmigrate\b/i.test(c)) return "tables (migrations)";
      const d = dernier(argsApres(c, /createdb(\.exe)?\s/i));
      return d ? `base « ${d} »` : undefined;
    }
    case "dependance": {
      const paquets = argsApres(c, /\b(require|install|add|get)\s/i);
      return paquets.length ? paquets.join(", ") : undefined;
    }
    case "config":
      return /\.env\b/.test(c) ? ".env" : undefined;
    default:
      return undefined;
  }
}

/** Décrit une étape : le déclaré d'abord, la forme de la commande ensuite. */
export function decrire(e: Etape): EtapeDecrite {
  const type = e.type ? normaliserType(e.type) : typeDeLaCommande(e);
  const cree = e.cree ?? creeDeLaCommande(e, type);
  const ouDeduit =
    type === "outil"
      ? POSTE
      : e.cwd
        ? `${e.cwd.replace(/[/\\]+$/, "")}/`
        : type === "base"
          ? SERVEUR_BD
          : RACINE;
  return {
    etape: e,
    type,
    cree,
    ou: e.ou ?? ouDeduit,
    pourquoi: e.pourquoi,
    deduit: { type: !e.type, cree: !e.cree && cree != null, ou: !e.ou },
  };
}

/** Les emplacements, dans l'ordre où la séquence les touche pour la première
 *  fois, avec ce qui y est créé. */
export function emplacements(etapes: EtapeDecrite[]): { ou: string; etapes: EtapeDecrite[] }[] {
  const parOu = new Map<string, EtapeDecrite[]>();
  for (const e of etapes) parOu.set(e.ou, [...(parOu.get(e.ou) ?? []), e]);
  return [...parOu.entries()].map(([ou, es]) => ({ ou, etapes: es }));
}

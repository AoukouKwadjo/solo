// Les **accès** d'un projet : toutes les portes par lesquelles on atteint
// l'application ou ses données depuis l'extérieur — le site, l'app mobile,
// l'API, la base en local ou en ligne, l'administration, un serveur SSH…
//
// Source : `.solo/acces.md`, écrit par `/solo-acces` — un bloc `::: acces` par
// porte. Un accès cite ses identifiants **par leur clé** (`secrets: [DB_PASSWORD]`) :
// la valeur vit chiffrée dans le coffre de la machine, jamais dans la
// connaissance (décisions n° 7 et 8 de CLAUDE.md).
//
// Pur et déterministe : mêmes blocs, mêmes accès, même ordre.

import type { NoeudConnaissance } from "../connaissance/RenduElement";

/** Le vocabulaire des genres — il choisit l'icône, rien d'autre. Un genre
 *  inconnu reste affiché (`autre`) : on ne jette pas un accès mal nommé. */
export const GENRES = [
  "web",
  "android",
  "ios",
  "bureau",
  "api",
  "bd",
  "admin",
  "ssh",
  "stockage",
  "autre",
] as const;
export type GenreAcces = (typeof GENRES)[number];

export interface ChampAcces {
  cle: string;
  valeur: string;
}

export interface Acces {
  code: string;
  nom: string;
  genre: GenreAcces;
  /** `local`, `recette`, `production`… tel qu'écrit. */
  environnement: string;
  /** URL, `hôte:port`, chemin d'un fichier de base… */
  adresse: string;
  /** Ce qu'il faut savoir pour y entrer, hors secrets (hôte, port, base,
   *  utilisateur…), dans l'ordre du fichier. */
  champs: ChampAcces[];
  /** Les clés du coffre dont l'accès a besoin. */
  secrets: string[];
  /** L'exécutable auquel l'accès mène (APK, installateur) : un chemin du
   *  projet, construit sur la machine, ou une adresse externe (release git,
   *  store, lien direct). Un accès n'est pas un script : il n'en lance aucun. */
  build: string;
  /** Le même build construit sur la machine, quand `build` est une adresse
   *  externe : la machine le lance, le téléphone suit l'adresse. */
  fichier: string;
  /** La version de ce build, telle qu'écrite dans l'accès. */
  version: string;
  /** D'où vient le build : `plateforme`, `git`, `store`, `lien`… tel qu'écrit,
   *  sinon déduit de `build`. */
  source: string;
  description: string;
}

function texte(v: unknown): string {
  if (typeof v === "string") return v.trim();
  if (typeof v === "number" || typeof v === "boolean") return String(v);
  return "";
}

function genre(v: unknown): GenreAcces {
  const g = texte(v).toLowerCase();
  return (GENRES as readonly string[]).includes(g) ? (g as GenreAcces) : "autre";
}

const CONNUS = new Set([
  "code", "nom", "titre", "genre", "environnement", "env", "adresse", "url", "secrets", "champs", "ordre",
  "build", "fichier", "version", "source",
]);

/** D'où vient un build quand l'accès ne le dit pas : un chemin du projet est
 *  construit sur la machine, une adresse vient d'ailleurs. */
export function sourceBuild(build: string, declaree: string): string {
  if (declaree) return declaree;
  if (!build) return "";
  if (!estWeb(build)) return "plateforme";
  if (/play\.google\.com|apps\.apple\.com|testflight\.apple\.com|microsoft\.com\/store/i.test(build)) return "store";
  if (/github\.com|gitlab\.|bitbucket\.org|gitea\./i.test(build)) return "git";
  return "lien";
}

function champs(props: Record<string, unknown>): ChampAcces[] {
  // `champs: { hote: …, port: … }` d'abord ; puis toute prop simple non connue
  // (un `port: 5432` écrit à plat ne doit pas disparaître).
  const liste: ChampAcces[] = [];
  const declares = props.champs;
  if (declares && typeof declares === "object" && !Array.isArray(declares)) {
    for (const [cle, valeur] of Object.entries(declares as Record<string, unknown>)) {
      const t = texte(valeur);
      if (t) liste.push({ cle, valeur: t });
    }
  }
  for (const [cle, valeur] of Object.entries(props)) {
    if (CONNUS.has(cle)) continue;
    const t = texte(valeur);
    if (t) liste.push({ cle, valeur: t });
  }
  return liste;
}

function secrets(v: unknown): string[] {
  if (Array.isArray(v)) return v.map(texte).filter(Boolean);
  const t = texte(v);
  return t ? t.split(",").map((s) => s.trim()).filter(Boolean) : [];
}

/** Les accès déclarés, depuis l'arbre de connaissance du projet. */
export function lireAcces(arbre: NoeudConnaissance[]): Acces[] {
  const racine = arbre.find((n) => n.type_code === "acces");
  if (!racine) return [];
  return racine.enfants
    .filter((n) => n.type_code === "acces")
    .map((n, i) => {
      const p = n.props;
      const nom = texte(p.nom) || texte(p.titre) || texte(p.code) || `Accès ${i + 1}`;
      return {
        code: texte(p.code) || n.cle || `acces-${i + 1}`,
        nom,
        genre: genre(p.genre),
        environnement: texte(p.environnement) || texte(p.env),
        adresse: texte(p.adresse) || texte(p.url),
        champs: champs(p),
        secrets: secrets(p.secrets),
        build: texte(p.build),
        fichier: texte(p.fichier),
        version: texte(p.version),
        source: sourceBuild(texte(p.build), texte(p.source)),
        description: n.corps.trim(),
      };
    });
}

/** Les accès qui utilisent cette clé du coffre — ce que modifier sa valeur
 *  touche. Calculé, jamais déclaré deux fois. */
export function usagesDe(cle: string, acces: Acces[]): Acces[] {
  return acces.filter((a) => a.secrets.includes(cle));
}

/** Une adresse qui s'ouvre dans un navigateur. */
export function estWeb(adresse: string): boolean {
  return /^https?:\/\//i.test(adresse);
}

/** Vrai si l'adresse désigne une application **de la machine** (`localhost`,
 *  `127.0.0.1`, `[::1]`, `*.localhost`, `*.test` de Laragon) : ouverte telle
 *  quelle au téléphone, elle désignerait le téléphone. Elle passe alors par le
 *  relais du tunnel. Miroir de `solo_core::…::relais::cible_locale`, qui reste
 *  le seul juge : ceci ne fait que choisir le chemin. */
export function estLocale(adresse: string): boolean {
  const m = /^http:\/\/([^/?#@]+)/i.exec(adresse.trim());
  if (!m) return false;
  const autorite = m[1].toLowerCase();
  const nom = autorite.startsWith("[") ? autorite.slice(0, autorite.indexOf("]") + 1) : autorite.replace(/:\d+$/, "");
  return (
    nom === "localhost" ||
    nom === "127.0.0.1" ||
    nom === "[::1]" ||
    (/^[a-z0-9.-]+$/.test(nom) && (nom.endsWith(".localhost") || nom.endsWith(".test")))
  );
}

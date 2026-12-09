import { useSyncExternalStore } from "react";

// Quel client est-ce ? Deux interfaces partagent les mêmes pages :
//
//   - le **bureau** (`index.html`) : la fenêtre native, ou un navigateur sur la
//     machine — il lance des scripts, relit `.solo/`, ouvre des dossiers ;
//   - le **mobile** (`mobile.html`) : un navigateur, souvent un téléphone, qui
//     **consulte** ce que l'agent sait déjà et répond aux questions, mais
//     n'agit jamais sur la machine (lancer, synchroniser, ouvrir, secrets).
//
// Le mode est fixé une fois, par le point d'entrée, avant le premier rendu : une
// page ne change pas de nature en cours de route.
//
// ⚠️ C'est un choix d'**affichage**, pas une barrière : le jeton est le même et
// l'agent répondrait. La barrière, le jour où le téléphone joindra l'agent par
// le réseau, sera le profil de l'agent (`capacites`), pas ce fichier.

export type ModeClient = "bureau" | "mobile";

let mode: ModeClient = "bureau";

/** Appelé par `src/mobile/main.tsx`, avant tout rendu. */
export function definirModeClient(m: ModeClient): void {
  mode = m;
}

export function modeClient(): ModeClient {
  return mode;
}

/** Vrai si ce client peut agir sur la machine (lancer, relire, ouvrir). */
export function surMachine(): boolean {
  return mode === "bureau";
}

// ## Deux coquilles pour le client web
//
// Le client web (`mobile.html`, la PWA) a deux coquilles, choisies par la
// largeur : la coquille **téléphone** (onglets en bas, modules dans un bouton
// flottant, sélecteurs rangés dans des feuilles) et, au-delà de ce seuil, celle
// du **bureau** — moins ce qui agit sur la machine. Un seul seuil, ici.

const LARGE = "(min-width: 1024px)";

function ecouterLarge(rappel: () => void): () => void {
  const m = window.matchMedia(LARGE);
  m.addEventListener("change", rappel);
  return () => m.removeEventListener("change", rappel);
}

const estLarge = () => window.matchMedia(LARGE).matches;

/** Vrai quand la page prend la coquille téléphone : client web ET écran étroit.
 *  C'est la question que posent les en-têtes (un bouton ou des sélecteurs ?)
 *  et le bouton plein écran (sous le bouton flottant ?). */
export function useCompact(): boolean {
  const large = useSyncExternalStore(ecouterLarge, estLarge);
  return !surMachine() && !large;
}

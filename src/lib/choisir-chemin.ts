// Choisir un fichier ou un dossier, quel que soit le support.
//
// Les composants appelaient directement le sélecteur natif de Tauri : dans un
// onglet de navigateur, il n'existe pas et l'appel échoue. Ce module applique
// la décision du store de capacités (tâche `archi-capacites`) :
//
//   « ici »      → le sélecteur natif de la fenêtre ;
//   « deporter » → l'agent parcourt le disque, l'interface affiche le contenu ;
//   « masquer »  → on ne devrait pas être appelé ; on le dit clairement.
//
// L'appelant garde exactement la même forme qu'avant : une promesse qui rend un
// chemin, ou `null` si l'utilisateur renonce.

import { useCapacitesStore } from "../stores/capacites";

export interface OptionsChemin {
  titre: string;
  /** Choisir un dossier plutôt qu'un fichier. */
  dossier?: boolean;
  /** Extensions acceptées (sans point), pour un fichier. */
  extensions?: string[];
}

/** Demande de choix en attente, servie par `SelecteurChemin`. */
export interface DemandeChemin {
  options: OptionsChemin;
  resoudre: (chemin: string | null) => void;
}

// Mediateur minuscule entre une promesse et un composant React : la fonction
// dépose la demande, la modale la sert, puis la promesse se résout. Sans lui,
// il faudrait remonter un état d'ouverture dans chacun des appelants.
let deposer: ((demande: DemandeChemin) => void) | null = null;

/** Branche la modale de parcours (appelé une fois, au montage). */
export function brancherSelecteur(fn: ((d: DemandeChemin) => void) | null) {
  deposer = fn;
}

async function choisirNatif(options: OptionsChemin): Promise<string | null> {
  // Import différé : le module Tauri n'a rien à faire dans le bundle chargé par
  // un navigateur ordinaire.
  const { open } = await import("@tauri-apps/plugin-dialog");
  const choix = await open({
    title: options.titre,
    directory: options.dossier ?? false,
    filters: options.extensions?.length
      ? [{ name: "Fichiers", extensions: options.extensions }]
      : undefined,
  });
  return typeof choix === "string" ? choix : null;
}

function choisirDeporte(options: OptionsChemin): Promise<string | null> {
  if (!deposer) {
    return Promise.reject(
      new Error("le sélecteur de chemin n'est pas monté dans l'interface"),
    );
  }
  return new Promise((resoudre) => deposer?.({ options, resoudre }));
}

/**
 * Choisit un chemin par la voie disponible sur ce support.
 * Rend `null` si l'utilisateur annule.
 */
export function choisirChemin(options: OptionsChemin): Promise<string | null> {
  switch (useCapacitesStore.getState().issue("choisir-chemin")) {
    case "ici":
      return choisirNatif(options);
    case "deporter":
      return choisirDeporte(options);
    case "masquer":
      return Promise.reject(
        new Error(
          "aucun moyen de choisir un fichier ici : ni sélecteur natif, ni agent avec accès disque",
        ),
      );
  }
}

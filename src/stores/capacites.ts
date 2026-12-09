// Store Zustand du domaine "capacités" (tâche d'idéation `archi-capacites`).
//
// Deux sources, jamais confondues :
//   - ce que le CLIENT sait faire ici — un sélecteur de fichiers natif existe
//     dans la fenêtre, pas dans un onglet de navigateur ;
//   - ce que l'AGENT sait faire — il l'annonce, on ne le suppose pas.
//
// De leur croisement sort l'une des **trois** issues, jamais deux :
//   « ici » (faire sur place) · « deporter » (l'agent le fait) · « masquer ».
// La parité dégradée devient assumée plutôt que subie : un bouton qui ne peut
// rien faire ne s'affiche pas, au lieu d'échouer une fois cliqué.

import { create } from "zustand";

import { capacitesApi } from "../lib/bridge-api";
import { surMachine } from "../lib/mode-client";
import type { CapacitesAgent } from "../types";

export type Issue = "ici" | "deporter" | "masquer";

/** Les actions dont la faisabilité dépend du support. */
export type Action =
  | "choisir-chemin"
  | "executer-commande"
  | "lire-secret";

/** Le client courant tourne-t-il dans la fenêtre native ? */
export function dansLaFenetre(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/**
 * Le cœur de la décision, isolé et sans effet de bord pour rester lisible :
 * une action, ce que le client sait faire, ce que l'agent annonce → une issue.
 */
export function resoudre(
  action: Action,
  fenetre: boolean,
  agent: CapacitesAgent | null,
): Issue {
  switch (action) {
    // Choisir un fichier ou un dossier : le natif si on l'a, sinon l'agent
    // parcourt le disque à notre place, sinon rien n'est possible.
    case "choisir-chemin":
      if (fenetre) return "ici";
      if (agent?.disque) return "deporter";
      return "masquer";

    // Exécuter et lire un secret ne se font jamais dans le client : soit un
    // agent capable existe, soit l'action n'a pas lieu d'être proposée.
    case "executer-commande":
      return agent?.runner ? "deporter" : "masquer";
    case "lire-secret":
      return agent?.coffre ? "deporter" : "masquer";
  }
}

interface CapacitesState {
  agent: CapacitesAgent | null;
  /** Tant que l'annonce n'est pas revenue, on ne décide de rien. */
  chargement: boolean;
  erreur: string | null;
  charger: () => Promise<void>;
  /** Issue pour une action, selon le support courant. */
  issue: (action: Action) => Issue;
}

export const useCapacitesStore = create<CapacitesState>((set, get) => ({
  agent: null,
  chargement: false,
  erreur: null,

  charger: async () => {
    if (get().agent || get().chargement) return;
    set({ chargement: true, erreur: null });
    try {
      set({ agent: await capacitesApi.lire(), chargement: false });
    } catch (e) {
      // Agent injoignable : on n'invente pas de capacités. Tout sera masqué,
      // ce qui est le comportement honnête.
      set({ erreur: String(e), chargement: false });
    }
  },

  // Le client mobile consulte : quoi que l'agent annonce, il ne choisit pas de
  // chemin, n'exécute rien et ne lit aucun secret (`lib/mode-client.ts`).
  issue: (action) => (surMachine() ? resoudre(action, dansLaFenetre(), get().agent) : "masquer"),
}));

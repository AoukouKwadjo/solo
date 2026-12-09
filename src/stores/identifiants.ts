// Store Zustand du domaine « identifiants » : la clé du coffre qu'un autre
// écran demande de montrer. Le détail d'un accès (Lancement) floute ses
// identifiants ; un clic ouvre Projet › Identifiants **sur cette clé** — deux
// onglets différents, d'où un store plutôt qu'une prop.

import { create } from "zustand";

interface IdentifiantsState {
  /** `projetId:cle` — la clé à mettre en évidence, une fois. */
  vise: string | null;
  viser: (projetId: number, cle: string) => void;
  oublier: () => void;
}

export const useIdentifiantsStore = create<IdentifiantsState>((set) => ({
  vise: null,
  viser: (projetId, cle) => set({ vise: `${projetId}:${cle}` }),
  oublier: () => set({ vise: null }),
}));

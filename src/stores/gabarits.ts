// Store Zustand du domaine "gabarits" : le projet dont on met à jour les
// gabarits de `.claude/`. Un store et non un état local parce que l'action
// s'ouvre depuis deux endroits — la Fiche et le menu contextuel d'un projet —
// et que le menu se démonte dès qu'on clique : la modale doit vivre ailleurs
// (`ModaleMajGabarits`, montée une fois dans le bureau).

import { create } from "zustand";

export interface ProjetGabarits {
  id: number;
  nom: string;
}

interface GabaritsState {
  projet: ProjetGabarits | null;
  ouvrir: (projet: ProjetGabarits) => void;
  fermer: () => void;
}

export const useGabaritsStore = create<GabaritsState>((set) => ({
  projet: null,
  ouvrir: (projet) => set({ projet }),
  fermer: () => set({ projet: null }),
}));

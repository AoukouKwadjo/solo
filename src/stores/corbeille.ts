// Store Zustand du domaine « corbeille » : les projets dont on demande la
// suppression définitive. Un store et non un état local, parce que la demande
// part d'un menu contextuel qui se démonte au clic ; la fenêtre de
// confirmation (`DialogueSuppression`) est montée une fois, au bureau comme au
// téléphone.

import { create } from "zustand";

import type { ProjetAvecTags } from "../types";

interface CorbeilleState {
  aSupprimer: ProjetAvecTags[] | null;
  demander: (projets: ProjetAvecTags[]) => void;
  fermer: () => void;
}

export const useCorbeilleStore = create<CorbeilleState>((set) => ({
  aSupprimer: null,
  demander: (projets) => set({ aSupprimer: projets.length > 0 ? projets : null }),
  fermer: () => set({ aSupprimer: null }),
}));

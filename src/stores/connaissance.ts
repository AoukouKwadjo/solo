// Révision de la connaissance d'un projet.
//
// Les pages d'un projet restent montées quand on les quitte (`WindowsLayer`) :
// elles gardent leur sélection, leurs filtres, leur défilement. La contrepartie
// est qu'elles ne rechargent plus leurs données en revenant. Ce compteur la lève :
// toute ingestion (une « Synchroniser » depuis n'importe quel onglet) l'incrémente,
// et chaque page qui lit la connaissance le met dans les dépendances de son
// chargement — elle recharge ses données sans perdre son état.

import { create } from "zustand";

interface ConnaissanceState {
  revision: Record<number, number>;
  signaler: (projetId: number) => void;
}

export const useConnaissanceStore = create<ConnaissanceState>((set) => ({
  revision: {},
  signaler: (projetId) =>
    set((s) => ({ revision: { ...s.revision, [projetId]: (s.revision[projetId] ?? 0) + 1 } })),
}));

/** La révision courante de la connaissance d'un projet. */
export function useRevision(projetId: number): number {
  return useConnaissanceStore((s) => s.revision[projetId] ?? 0);
}

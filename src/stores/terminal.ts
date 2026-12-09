// Store Zustand du domaine "terminal" : le panneau Exécution de l'onglet
// Lancement, par projet — ouvert ou non, et l'onglet de session au premier
// plan. Un store parce que tous les boutons « Exécution » de l'onglet (en-tête,
// chaque séquence, chaque étape du scaffold) ouvrent le même panneau sur une
// session précise.

import { create } from "zustand";

interface Panneau {
  ouvert: boolean;
  /** La session au premier plan ; `null` = la plus récente. */
  actif: number | null;
}

interface TerminalState {
  panneaux: Record<number, Panneau>;
  /** Ouvre le panneau du projet, sur `session` si elle est donnée. */
  montrer: (projetId: number, session?: number | null) => void;
  basculer: (projetId: number) => void;
  choisir: (projetId: number, session: number | null) => void;
}

const FERME: Panneau = { ouvert: false, actif: null };

export const useTerminalStore = create<TerminalState>((set) => ({
  panneaux: {},
  montrer: (projetId, session) =>
    set((s) => ({
      panneaux: {
        ...s.panneaux,
        [projetId]: {
          ouvert: true,
          actif: session ?? s.panneaux[projetId]?.actif ?? null,
        },
      },
    })),
  basculer: (projetId) =>
    set((s) => {
      const p = s.panneaux[projetId] ?? FERME;
      return { panneaux: { ...s.panneaux, [projetId]: { ...p, ouvert: !p.ouvert } } };
    }),
  choisir: (projetId, session) =>
    set((s) => {
      const p = s.panneaux[projetId] ?? FERME;
      return { panneaux: { ...s.panneaux, [projetId]: { ...p, actif: session } } };
    }),
}));

export function usePanneauTerminal(projetId: number): Panneau {
  return useTerminalStore((s) => s.panneaux[projetId] ?? FERME);
}

// Store Zustand du domaine « mentions » : ce que désigne chaque `[[code]]` d'un
// projet. Un texte peut en contenir des dizaines, et chaque bloc markdown est
// un composant à part : la liste est demandée **une fois** par révision de la
// connaissance (`stores/connaissance.ts`), pas une fois par mention.

import { create } from "zustand";

import { mentionsApi } from "../lib/bridge-api";
import type { CibleMention } from "../types";

interface Entree {
  revision: number;
  cibles: Map<string, CibleMention>;
}

interface MentionsState {
  parProjet: Record<number, Entree>;
  enCours: Record<number, number>;
  assurer: (projetId: number, revision: number) => void;
}

export const useMentionsStore = create<MentionsState>((set, get) => ({
  parProjet: {},
  enCours: {},
  assurer: (projetId, revision) => {
    const e = get().parProjet[projetId];
    if (e && e.revision === revision) return;
    if (get().enCours[projetId] === revision) return;
    set((s) => ({ enCours: { ...s.enCours, [projetId]: revision } }));
    mentionsApi
      .cibles(projetId)
      .then((liste) =>
        set((s) => ({
          parProjet: { ...s.parProjet, [projetId]: { revision, cibles: new Map(liste.map((c) => [c.code, c])) } },
        })),
      )
      // Sans la liste, une mention reste lisible : elle n'est simplement pas un lien.
      .catch(() => undefined);
  },
}));

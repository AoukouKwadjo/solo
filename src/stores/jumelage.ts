// Store Zustand du domaine « jumelage » de l'app native du téléphone
// (`src-mobile`) : l'app sait-elle quel agent joindre ?
//
// Un store et non un état local : c'est `bridge-api` qui apprend la révocation
// (un 401), et la coquille qui doit alors remontrer l'écran de jumelage.

import { create } from "zustand";

/** `inconnu` : pas encore demandé à l'app. Hors de l'app native, toujours
 *  `jumele` — le navigateur a sa propre voie (`lib/appareil.ts`). */
export type EtatJumelage = "inconnu" | "a-jumeler" | "jumele";

interface JumelageState {
  etat: EtatJumelage;
  /** L'agent jumelé (`http://100.x:47821`), pour l'afficher. */
  base: string | null;
  definir: (base: string | null) => void;
}

export const useJumelageStore = create<JumelageState>((set) => ({
  etat: "inconnu",
  base: null,
  definir: (base) => set({ base, etat: base ? "jumele" : "a-jumeler" }),
}));

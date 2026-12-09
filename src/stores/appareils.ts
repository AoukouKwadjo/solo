// Store Zustand du domaine « appareils » : la modale des appareils jumelés est-
// elle ouverte ? Un store et non un état local : elle s'ouvre depuis le menu du
// bureau, qui se démonte au clic, et depuis le bouton du coin de la liste.

import { create } from "zustand";

interface AppareilsState {
  ouverte: boolean;
  ouvrir: () => void;
  fermer: () => void;
}

export const useAppareilsStore = create<AppareilsState>((set) => ({
  ouverte: false,
  ouvrir: () => set({ ouverte: true }),
  fermer: () => set({ ouverte: false }),
}));

// Store Zustand des notifications (toasts), notamment pour les fonctionnalités
// encore en stub (« à venir »).

import { create } from "zustand";

export type TypeNotif = "info" | "succes" | "erreur";

export interface Notification {
  id: number;
  message: string;
  type: TypeNotif;
}

interface NotifState {
  notifications: Notification[];
  notifier: (message: string, type?: TypeNotif) => void;
  retirer: (id: number) => void;
}

let compteur = 0;

/** Au-delà, les erreurs les plus anciennes cèdent la place : une pile qui
 *  couvre l'écran ne se lit plus. */
const ERREURS_MAX = 4;

export const useNotificationsStore = create<NotifState>((set) => ({
  notifications: [],

  notifier: (brut, typeDemande = "info") => {
    // Un geste mis en file (attente de confirmation sur la machine, ou de
    // connexion) et une coupure passagère ne sont pas des erreurs : les
    // appelants les attrapent comme les autres (`String(e)`), on les montre
    // comme des messages qui s'effacent (`MiseEnFile`, `HorsConnexion` dans
    // `lib/bridge-api.ts`).
    const passager = /^(MiseEnFile|HorsConnexion): /.exec(brut);
    const message = passager ? brut.slice(passager[0].length) : brut;
    const type: TypeNotif = passager ? "info" : typeDemande;
    const id = ++compteur;
    set((s) => {
      const notifications = [...s.notifications, { id, message, type }];
      const erreurs = notifications.filter((n) => n.type === "erreur");
      const enTrop = new Set(
        erreurs.slice(0, Math.max(0, erreurs.length - ERREURS_MAX)).map((n) => n.id),
      );
      return { notifications: notifications.filter((n) => !enTrop.has(n.id)) };
    });
    // Une erreur reste jusqu'à ce qu'on la ferme : il faut le temps de la lire,
    // de la sélectionner et de la copier. Les autres disparaissent seules.
    if (type === "erreur") return;
    setTimeout(() => {
      set((s) => ({
        notifications: s.notifications.filter((n) => n.id !== id),
      }));
    }, 3500);
  },

  retirer: (id) =>
    set((s) => ({
      notifications: s.notifications.filter((n) => n.id !== id),
    })),
}));

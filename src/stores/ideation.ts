// Store Zustand du domaine "ideation" : quelle idéation (nommée + datée) est
// affichée dans la fenêtre Idée, et l'état de la modal de sélection. État
// PUREMENT UI (aucun IPC) — l'idéation est portée par le front-matter des
// fichiers `.solo/idee/`, ingéré comme le reste. Un store est nécessaire car
// chaque onglet de la fenêtre Idée est une instance séparée d'`IdeeProjet` : un
// `useState` local ne se partagerait pas entre onglets.
//
// Tout est indexé par `projetId` (plusieurs fenêtres Idée possibles).

import { create } from "zustand";

interface IdeationState {
  /** Idéation courante par projet. Absent = pas encore choisie (l'UI présélectionne
   *  la plus récente) ; `""` = « toutes les idéations », choisi dans la modal. */
  courante: Record<number, string>;
  /** Bornes de date (ISO `AAAA-MM-JJ`) filtrant la LISTE des idéations de la modal
   *  (`""` = borne non posée). Filtre inclusif `de ≤ date ≤ a`. */
  dateDe: Record<number, string>;
  dateA: Record<number, string>;
  /** Modal de sélection ouverte ? (par projet). */
  modalOuverte: Record<number, boolean>;
  choisirIdeation: (projetId: number, nom: string) => void;
  choisirDateDe: (projetId: number, date: string) => void;
  choisirDateA: (projetId: number, date: string) => void;
  ouvrirModal: (projetId: number) => void;
  fermerModal: (projetId: number) => void;
}

export const useIdeationStore = create<IdeationState>((set) => ({
  courante: {},
  dateDe: {},
  dateA: {},
  modalOuverte: {},
  choisirIdeation: (projetId, nom) =>
    set((s) => ({ courante: { ...s.courante, [projetId]: nom } })),
  choisirDateDe: (projetId, date) =>
    set((s) => ({ dateDe: { ...s.dateDe, [projetId]: date } })),
  choisirDateA: (projetId, date) =>
    set((s) => ({ dateA: { ...s.dateA, [projetId]: date } })),
  ouvrirModal: (projetId) =>
    set((s) => ({ modalOuverte: { ...s.modalOuverte, [projetId]: true } })),
  fermerModal: (projetId) =>
    set((s) => ({ modalOuverte: { ...s.modalOuverte, [projetId]: false } })),
}));

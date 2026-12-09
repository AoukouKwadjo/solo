// Store Zustand du domaine "projects" (un store par domaine, règle code-style).
// Source de vérité côté UI ; délègue toute persistance au core via bridge-api.

import { create } from "zustand";

import { dossiersApi, projetsApi } from "../lib/bridge-api";
import type {
  Dossier,
  ModifProjet,
  NouveauProjet,
  Projet,
  ProjetAvecTags,
} from "../types";

interface ProjetsState {
  items: ProjetAvecTags[];
  dossiers: Dossier[];
  chargement: boolean;
  erreur: string | null;
  charger: () => Promise<void>;
  creer: (nouveau: NouveauProjet, tagInitial?: string) => Promise<Projet>;
  modifier: (id: number, modif: ModifProjet) => Promise<void>;
  /** Suppression définitive d'un projet de la corbeille (confirmée avant). */
  supprimer: (id: number, nom: string) => Promise<void>;
  assignerTag: (projetId: number, libelle: string) => Promise<void>;
  retirerTag: (projetId: number, tagId: number) => Promise<void>;
  creerDossier: (nom: string, parentId?: number | null) => Promise<Dossier>;
  renommerDossier: (id: number, nom: string) => Promise<void>;
  supprimerDossier: (id: number) => Promise<void>;
  ajouterAuDossier: (projetId: number, dossierId: number) => Promise<void>;
  retirerDuDossier: (projetId: number, dossierId: number) => Promise<void>;
  definirDossiers: (projetId: number, dossierIds: number[]) => Promise<void>;
}

export const useProjetsStore = create<ProjetsState>((set) => {
  const recharger = async () => {
    const [items, dossiers] = await Promise.all([
      projetsApi.listerAvecTags(),
      dossiersApi.lister(),
    ]);
    set({ items, dossiers, chargement: false });
  };

  return {
    items: [],
    dossiers: [],
    chargement: false,
    erreur: null,

    charger: async () => {
      set({ chargement: true, erreur: null });
      try {
        await recharger();
      } catch (e) {
        set({ erreur: String(e), chargement: false });
      }
    },

    creer: async (nouveau, tagInitial) => {
      const projet = await projetsApi.creer(nouveau);
      if (tagInitial && tagInitial.trim() !== "") {
        await projetsApi.assignerTag(projet.id, tagInitial.trim());
      }
      await recharger();
      return projet;
    },

    modifier: async (id, modif) => {
      await projetsApi.modifier(id, modif);
      await recharger();
    },

    supprimer: async (id, nom) => {
      await projetsApi.supprimer(id, { action: `Supprimer définitivement « ${nom} »`, projetId: id });
      await recharger();
    },

    assignerTag: async (projetId, libelle) => {
      await projetsApi.assignerTag(projetId, libelle);
      await recharger();
    },

    retirerTag: async (projetId, tagId) => {
      await projetsApi.retirerTag(projetId, tagId);
      await recharger();
    },

    creerDossier: async (nom, parentId) => {
      const dossier = await dossiersApi.creer(nom, parentId);
      await recharger();
      return dossier;
    },

    renommerDossier: async (id, nom) => {
      await dossiersApi.renommer(id, nom);
      await recharger();
    },

    supprimerDossier: async (id) => {
      await dossiersApi.supprimer(id);
      await recharger();
    },

    ajouterAuDossier: async (projetId, dossierId) => {
      await dossiersApi.ajouterProjet(projetId, dossierId);
      await recharger();
    },

    retirerDuDossier: async (projetId, dossierId) => {
      await dossiersApi.retirerProjet(projetId, dossierId);
      await recharger();
    },

    definirDossiers: async (projetId, dossierIds) => {
      await dossiersApi.definirDossiers(projetId, dossierIds);
      await recharger();
    },
  };
});

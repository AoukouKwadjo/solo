// Filtres cumulatifs de la liste des projets (bureau et téléphone) : croisement
// déterministe entre les critères choisis (recherche libre, type, tag, dossier,
// ancienneté) et les attributs d'un projet. Pas d'IA — juste un prédicat. La
// recherche s'applique au descriptif (nom, description, type, tags) ; les autres
// critères (posés dans la modale de filtres) se cumulent en ET.
//
// L'état d'un projet n'est **pas** un critère de filtre (retiré le 2026-12-04,
// à la demande du développeur) : les archivés sont masqués en amont, le reste
// se trie par dernière modification.

import type { ProjetAvecTags } from "../../types";
import { sousArbreIds } from "./dossiers-ui";
import type { Dossier } from "../../types";

/** La corbeille, comme si c'était un dossier : les projets à l'état `archive`.
 *  Un identifiant qu'aucun dossier réel ne peut porter. */
export const CORBEILLE = -1;

/** Le dossier « Masqué » (rôle `masque`), s'il est connu. */
export function idMasque(dossiers: Dossier[]): number | null {
  return dossiers.find((d) => d.role === "masque")?.id ?? null;
}

/** Tranches d'ancienneté (dernière activité, à défaut date de création). */
export type Anciennete = "7j" | "30j" | "90j" | "vieux";

export const ANCIENNETE_LABEL: Record<Anciennete, string> = {
  "7j": "≤ 7 j",
  "30j": "≤ 30 j",
  "90j": "≤ 90 j",
  vieux: "> 90 j",
};

export const ANCIENNETES: Anciennete[] = ["7j", "30j", "90j", "vieux"];

export interface Filtres {
  /** Recherche libre (nom + description + type + tags). */
  recherche: string;
  types: Set<string>;
  tags: Set<number>;
  anciennetes: Set<Anciennete>;
}

export function filtresVides(): Filtres {
  return {
    recherche: "",
    types: new Set(),
    tags: new Set(),
    anciennetes: new Set(),
  };
}

/** Nombre de critères structurés actifs (hors recherche) — sert au badge du bouton. */
export function nbFiltresStructures(f: Filtres): number {
  return f.types.size + f.tags.size + f.anciennetes.size;
}

/** Tranche d'ancienneté d'un projet, dérivée de sa dernière activité (ou création). */
export function ancienneteDe(projet: ProjetAvecTags): Anciennete {
  const ref = projet.derniere_activite_le ?? projet.cree_le;
  const jours = Math.floor((Date.now() - new Date(ref).getTime()) / 86_400_000);
  if (jours <= 7) return "7j";
  if (jours <= 30) return "30j";
  if (jours <= 90) return "90j";
  return "vieux";
}

/** Prédicat de visibilité d'un projet : filtre par dossier (barre) + filtres
 *  cumulés (recherche + critères structurés de la modale).
 *
 *  Deux règles passent avant tout : un projet de la **corbeille** n'est vu que
 *  dans la corbeille (`dossier = CORBEILLE`), et un projet rangé dans
 *  **« Masqué »** n'est vu que dans ce dossier — ni dans « Tous », ni dans ses
 *  autres dossiers. Le bureau et le téléphone partagent ce seul prédicat. */
export function passeFiltres(
  projet: ProjetAvecTags,
  f: Filtres,
  dossier: number | null,
  dossiers: Dossier[],
): boolean {
  if (dossier === CORBEILLE) {
    if (projet.etat !== "archive") return false;
  } else if (projet.etat === "archive") {
    return false;
  }
  const masque = idMasque(dossiers);
  if (masque !== null && dossier !== masque && dossier !== CORBEILLE && projet.dossier_ids.includes(masque)) {
    return false;
  }
  if (dossier != null && dossier !== CORBEILLE) {
    const ids = sousArbreIds(dossiers, dossier);
    if (!projet.dossier_ids.some((id) => ids.has(id))) return false;
  }

  const q = f.recherche.trim().toLowerCase();
  if (q) {
    const foin = [
      projet.nom,
      projet.description ?? "",
      projet.type ?? "",
      ...projet.tags.map((t) => t.libelle),
    ]
      .join(" ")
      .toLowerCase();
    if (!foin.includes(q)) return false;
  }

  if (f.types.size > 0) {
    if (projet.type == null || !f.types.has(projet.type)) return false;
  }

  if (f.tags.size > 0 && !projet.tags.some((t) => f.tags.has(t.id))) {
    return false;
  }

  if (f.anciennetes.size > 0 && !f.anciennetes.has(ancienneteDe(projet))) {
    return false;
  }

  return true;
}

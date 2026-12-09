// Helpers d'arborescence des dossiers de bureau : reconstruction de l'arbre
// depuis la liste plate (`parent_id`), sous-arbre d'ids pour le filtrage, et
// chemin lisible « Parent / Enfant » pour les menus.

import type { Dossier } from "../../types";

export interface NoeudDossier extends Dossier {
  enfants: NoeudDossier[];
}

/** Reconstruit l'arbre des dossiers (racines = `parent_id` null ou orphelin). */
export function construireArbreDossiers(dossiers: Dossier[]): NoeudDossier[] {
  const parId = new Map<number, NoeudDossier>(
    dossiers.map((d) => [d.id, { ...d, enfants: [] }]),
  );
  const racines: NoeudDossier[] = [];
  for (const noeud of parId.values()) {
    const parent =
      noeud.parent_id != null ? parId.get(noeud.parent_id) : undefined;
    if (parent) parent.enfants.push(noeud);
    else racines.push(noeud);
  }
  return racines;
}

/** Ids d'un dossier **et de tous ses descendants** (pour filtrer la grille). */
export function sousArbreIds(dossiers: Dossier[], racineId: number): Set<number> {
  const enfantsDe = new Map<number, number[]>();
  for (const d of dossiers) {
    if (d.parent_id != null) {
      const l = enfantsDe.get(d.parent_id) ?? [];
      l.push(d.id);
      enfantsDe.set(d.parent_id, l);
    }
  }
  const ids = new Set<number>();
  const pile = [racineId];
  while (pile.length) {
    const id = pile.pop() as number;
    if (ids.has(id)) continue;
    ids.add(id);
    for (const c of enfantsDe.get(id) ?? []) pile.push(c);
  }
  return ids;
}

/** Aplatit un sous-arbre en liste ordonnée `(dossier, profondeur)` pour un menu. */
export function aplatirDossiers(
  racines: NoeudDossier[],
  profondeur = 0,
): { dossier: NoeudDossier; profondeur: number }[] {
  const out: { dossier: NoeudDossier; profondeur: number }[] = [];
  for (const noeud of racines) {
    out.push({ dossier: noeud, profondeur });
    out.push(...aplatirDossiers(noeud.enfants, profondeur + 1));
  }
  return out;
}

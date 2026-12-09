// Reconstruit l'arbre `NoeudConnaissance` depuis la liste plate renvoyée par
// `lister_connaissance` (le core renvoie à plat + `parent_id` ; l'UI imbrique).
// Partagé par tous les rendus de connaissance (Fiche, dump, sections).

import type { ElementConnaissance } from "../../types";
import type { NoeudConnaissance } from "./RenduElement";

function parse(e: ElementConnaissance): NoeudConnaissance {
  let props: Record<string, unknown> = {};
  let corps = "";
  try {
    const v = JSON.parse(e.valeur) as { props?: unknown; corps?: unknown };
    if (v.props && typeof v.props === "object") {
      props = v.props as Record<string, unknown>;
    }
    if (typeof v.corps === "string") corps = v.corps;
  } catch {
    /* valeur non-JSON : ignorée */
  }
  return { id: e.id, type_code: e.type_code, cle: e.cle, props, corps, enfants: [] };
}

export function construireArbre(
  elements: ElementConnaissance[],
): NoeudConnaissance[] {
  const map = new Map<number, NoeudConnaissance>();
  const lignes = elements.map((e) => {
    const n = parse(e);
    map.set(e.id, n);
    return { e, n };
  });
  const racines: NoeudConnaissance[] = [];
  for (const { e, n } of lignes) {
    const parent = e.parent_id != null ? map.get(e.parent_id) : undefined;
    if (parent) parent.enfants.push(n);
    else racines.push(n);
  }
  return racines;
}

// `[[code]]` et `[[code|libellé]]` : citer un élément de connaissance. Le code
// est celui que l'élément a reçu en entrant (une action `hh-12`, un thème, une
// feature), le nom d'une idéation, ou le code d'une note.
//
// Ce fichier dit **où** mène une cible : le cœur dit ce qu'un code désigne
// (`mentions.rs`), l'interface seule connaît ses écrans. Pur.

import type { CibleMention } from "../../types";

export const MOTIF_MENTION = /\[\[([^\]|\n]+?)(?:\|([^\]\n]+))?\]\]/g;

/** Préfixe des liens fabriqués par `remarqueMentions` : une ancre, que
 *  react-markdown laisse passer telle quelle. */
export const PREFIXE_LIEN = "#mention:";

export interface Zone {
  module: string;
  onglet: string;
}

const PAR_TYPE: Record<string, Zone> = {
  notes: { module: "documents", onglet: "notes" },
  ideation: { module: "ideation", onglet: "mindmap" },
  "idee-mindmap": { module: "ideation", onglet: "mindmap" },
  "idee-how-how": { module: "ideation", onglet: "how-how" },
  "idee-ishikawa": { module: "ideation", onglet: "how-how" },
  "idee-triz": { module: "ideation", onglet: "how-how" },
  "idee-domaines": { module: "ideation", onglet: "sitemap" },
  "idee-workflow": { module: "ideation", onglet: "taches" },
  "idee-techno": { module: "ideation", onglet: "techno" },
  personas: { module: "persona", onglet: "personas" },
  audit: { module: "persona", onglet: "analyses" },
  "diagramme-cas-utilisation": { module: "diagrammes", onglet: "cas-utilisation" },
  "diagramme-mct": { module: "diagrammes", onglet: "mct" },
  "diagramme-sequence": { module: "diagrammes", onglet: "sequence" },
  "diagramme-mcd": { module: "diagrammes", onglet: "mcd" },
  fiche: { module: "projet", onglet: "fiche" },
  acces: { module: "projet", onglet: "lancement" },
  secrets: { module: "projet", onglet: "identifiants" },
};

/** L'écran d'une cible, d'après le fichier d'où elle vient. `null` : Solo n'a
 *  pas d'écran pour ce genre de fichier — la mention reste du texte. */
export function zoneDe(c: CibleMention): Zone | null {
  if (c.genre === "note") return PAR_TYPE.notes;
  if (c.genre === "ideation") return PAR_TYPE.ideation;
  const t = c.racine_type;
  if (PAR_TYPE[t]) return PAR_TYPE[t];
  if (t.startsWith("script")) return { module: "projet", onglet: "lancement" };
  if (t.startsWith("idee")) return PAR_TYPE.ideation;
  if (t.startsWith("audit")) return PAR_TYPE.audit;
  if (t.startsWith("git")) return { module: "git", onglet: "etat" };
  return null;
}

/** Ce qu'on lit à la place du code. */
export function libelleDe(code: string, libelle: string | undefined, c: CibleMention | undefined): string {
  return libelle?.trim() || c?.titre || code;
}

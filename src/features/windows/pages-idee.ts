// Les libellés des étapes de la chaîne d'idéation. La fenêtre « Phase idée »
// qui les présentait en onglets a disparu : le module Idéation la remplace
// (`src/features/modules/declaration.ts`). Ne reste que le libellé d'une étape,
// dont `IdeeProjet` a besoin pour ses titres.

import type { EtapeIdee } from "../../stores/windows";

// Dans l'ordre de la chaîne méthodologique. Ishikawa et TRIZ n'y figurent plus :
// `/solo-howhow` les déroule lui-même avant le How-How, qui seul est affiché.
const ETAPES: { cle: EtapeIdee; titre: string }[] = [
  { cle: "mindmap", titre: "Mind map" },
  { cle: "how-how", titre: "How-How" },
  { cle: "sitemap", titre: "Domaines" },
  { cle: "priorites", titre: "Priorités" },
  { cle: "taches", titre: "Workflow" },
  { cle: "techno", titre: "Technologie" },
];

export function titreEtape(etape: EtapeIdee): string {
  return ETAPES.find((e) => e.cle === etape)?.titre ?? etape;
}

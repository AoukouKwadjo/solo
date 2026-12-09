// Helpers d'affichage du domaine projet (libellés, couleurs, glyphes d'icône).

import type { EtatProjet } from "../../types";

export const ETAT_LABEL: Record<EtatProjet, string> = {
  candidat: "Candidat",
  actif: "Actif",
  en_pause: "En pause",
  termine: "Terminé",
  archive: "Corbeille",
};

export const ETAT_BADGE: Record<EtatProjet, string> = {
  candidat: "bg-white/50 border border-green-700 text-green-900",
  actif: "bg-white/50 border border-emerald-700 text-emerald-900",
  en_pause: "bg-white/50 border border-amber-700 text-amber-900",
  termine: "bg-white/50 border border-sky-700 text-sky-900",
  archive: "bg-white/50 border border-zinc-700 text-zinc-900",
};

/** Couleur pleine de la pastille d'état affichée en coin de l'icône. */
export const ETAT_DOT: Record<EtatProjet, string> = {
  candidat: "bg-slate-400",
  actif: "bg-emerald-400",
  en_pause: "bg-amber-400",
  termine: "bg-sky-400",
  archive: "bg-zinc-500",
};

export const ETATS: EtatProjet[] = [
  "candidat",
  "actif",
  "en_pause",
  "termine",
  "archive",
];

/** Lettre affichée dans l'icône du projet, dérivée de son type. */
export function glypheType(type: string | null): string {
  return type ? type.charAt(0).toUpperCase() : "?";
}

/** Dégradé stable dérivé du type, pour colorer l'icône. */
export function couleurIcone(type: string | null): string {
  const palette = [
    "from-indigo-500 to-violet-600",
    "from-emerald-500 to-teal-600",
    "from-rose-500 to-pink-600",
    "from-amber-500 to-orange-600",
    "from-sky-500 to-blue-600",
  ];
  if (!type) return "from-zinc-600 to-zinc-700";
  let h = 0;
  for (let i = 0; i < type.length; i++) {
    h = (h * 31 + type.charCodeAt(i)) >>> 0;
  }
  return palette[h % palette.length];
}

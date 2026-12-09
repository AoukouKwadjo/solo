import type { EtatNote } from "../../types";

/** Comment dire l'état d'une note — un seul endroit pour la liste et l'éditeur. */
export const ETAT_NOTE: Record<
  EtatNote,
  { libelle: string; couleur: "success" | "warning" | "info" | "failure" | "gray"; aide: string }
> = {
  "a-jour": { libelle: "à jour", couleur: "success", aide: "Identique dans Solo et dans .solo/notes/." },
  "a-envoyer": {
    libelle: "à envoyer",
    couleur: "warning",
    aide: "Modifiée dans Solo : « Synchroniser » l'écrira dans .solo/notes/.",
  },
  "a-recevoir": {
    libelle: "modifiée dans le projet",
    couleur: "info",
    aide: "Le fichier a changé (l'IA du projet y a écrit) : « Synchroniser » le relira.",
  },
  conflit: {
    libelle: "conflit",
    couleur: "failure",
    aide: "Modifiée des deux côtés depuis le dernier échange : choisis la version à garder.",
  },
  envoyee: {
    libelle: "envoyée",
    couleur: "gray",
    aide: "Envoyée au projet. Ce qui a pu y changer depuis se voit devant la machine.",
  },
};

/** Les premières lignes lisibles d'une note : sans blocs, sans balisage. */
export function extrait(corps: string, longueur = 180): string {
  const sansBlocs = corps.replace(/^:::[\s\S]*?^:::\s*$/gm, " ");
  const texte = sansBlocs
    .replace(/\[\[([^\]|\n]+?)(?:\|([^\]\n]+))?\]\]/g, (_m, code: string, lib?: string) => lib ?? code)
    .replace(/[#>*_`~-]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return texte.length > longueur ? `${texte.slice(0, longueur)}…` : texte;
}

/** Ancienneté lisible d'une date ISO. */
export function depuis(iso: string): string {
  const s = Math.floor((Date.now() - new Date(iso).getTime()) / 1000);
  if (s < 90) return "à l'instant";
  if (s < 3600) return `il y a ${Math.floor(s / 60)} min`;
  if (s < 86_400) return `il y a ${Math.floor(s / 3600)} h`;
  return `il y a ${Math.floor(s / 86_400)} j`;
}

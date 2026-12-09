import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

// Fusionne des classes Tailwind en laissant la dernière gagner sur un même
// axe (`p-2` puis `p-4` → `p-4`). Sans ça, un `className` passé par un appelant
// ne peut pas surcharger le style par défaut d'une primitive : les deux classes
// coexistent et c'est l'ordre du CSS généré qui tranche, donc l'inverse de
// l'intention.
export function cn(...entrees: ClassValue[]) {
  return twMerge(clsx(entrees));
}

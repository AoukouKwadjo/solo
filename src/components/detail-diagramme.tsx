import { createContext, useContext, type ReactNode } from "react";

// Le canal par lequel un **bloc de diagramme** (swimlane, treemap…) remonte le
// nœud cliqué à la **page** qui l'affiche.
//
// Pourquoi un contexte, et pas une prop : `RenduElement` rend les blocs par un
// registre `type_code → composant`, récursivement. Faire descendre un callback
// de la page jusqu'au bloc obligerait chaque composant intermédiaire à le
// relayer — c'est précisément la particularisation qu'on veut éviter.
//
// Règle : quand une page fournit ce contexte (`PageDiagramme` le fait), le bloc
// N'AFFICHE PAS son propre panneau — il envoie, la page montre, dans le seul
// `DetailPanel` de la page. Hors d'une telle page (un bloc au fil d'un
// document), il n'y a pas de fournisseur et le bloc reste autonome.

export interface DetailDiagramme {
  id: string;
  titre: ReactNode;
  sousTitre?: ReactNode;
  contenu: ReactNode;
}

interface Canal {
  /** Identifiant du détail actuellement montré par la page (`null` = fermé). */
  courant: string | null;
  montrer: (d: DetailDiagramme | null) => void;
}

const Contexte = createContext<Canal | null>(null);

export const FournisseurDetail = Contexte.Provider;

/** `null` si le bloc n'est pas dans une page qui prend la main sur le détail. */
export function useDetailDiagramme(): Canal | null {
  return useContext(Contexte);
}

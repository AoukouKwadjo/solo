import { createContext, useContext } from "react";

/** Le projet ouvert, et comment s'y déplacer. Posé une fois autour du contenu
 *  d'un onglet (`contenuOnglet`) : une mention, où qu'elle soit rendue, sait
 *  ainsi vers quel écran aller sans qu'on le lui passe de page en page. */
export interface NavigationProjet {
  projetId: number;
  naviguer: (module: string, onglet: string) => void;
}

export const ContexteNavigation = createContext<NavigationProjet | null>(null);

export function useNavigationProjet(): NavigationProjet | null {
  return useContext(ContexteNavigation);
}

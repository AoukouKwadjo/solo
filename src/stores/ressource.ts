// Store Zustand du domaine « ressource » : la page affichée dans un onglet qui
// en contient plusieurs — à la manière d'une ressource Filament (liste, voir,
// créer, modifier). Documents › Notes est la première ; les onglets suivants
// de Documents suivront la même forme.
//
// Un store et non un état local : une mention `[[code]]` cliquée ailleurs doit
// pouvoir ouvrir une note précise, et l'onglet garde sa page quand on le quitte.

import { create } from "zustand";

export type PageRessource =
  | { page: "liste" }
  | { page: "creer" }
  | { page: "voir"; id: string }
  | { page: "modifier"; id: string };

const LISTE: PageRessource = { page: "liste" };

interface RessourceState {
  /** Par `projetId:ressource`. Absent = la liste. */
  pages: Record<string, PageRessource>;
  aller: (projetId: number, ressource: string, page: PageRessource) => void;
}

// Dans le client web, chaque page de ressource est une entrée de l'historique
// du navigateur : le bouton « retour » du téléphone repasse par « voir » avant
// de revenir à la liste des notes. Chaque entrée porte l'état complet des
// ressources, si bien qu'y revenir le restaure tel quel.
let historique = false;

export const useRessourceStore = create<RessourceState>((set, get) => ({
  pages: {},
  aller: (projetId, ressource, page) => {
    set((s) => ({ pages: { ...s.pages, [`${projetId}:${ressource}`]: page } }));
    if (historique) history.pushState({ solo: true, pages: get().pages }, "", window.location.hash);
  },
}));

/** Les pages des ressources telles qu'une entrée d'historique les a gardées. */
export function pagesDe(etat: unknown): Record<string, PageRessource> {
  return typeof etat === "object" && etat !== null && "pages" in etat
    ? (etat.pages as Record<string, PageRessource>)
    : {};
}

/** Branché une fois par la coquille du client web. */
export function suivreLHistorique(): void {
  if (historique) return;
  historique = true;
  window.addEventListener("popstate", (e) => useRessourceStore.setState({ pages: pagesDe(e.state) }));
}

/** La page courante d'une ressource, et le moyen d'en changer. */
export function usePageRessource(
  projetId: number,
  ressource: string,
): [PageRessource, (page: PageRessource) => void] {
  const page = useRessourceStore((s) => s.pages[`${projetId}:${ressource}`]) ?? LISTE;
  const aller = useRessourceStore((s) => s.aller);
  return [page, (p) => aller(projetId, ressource, p)];
}

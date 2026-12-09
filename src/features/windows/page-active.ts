import { createContext, useContext } from "react";

// Une page quittée reste montée (`WindowsLayer`). Ce qu'elle affiche **hors de sa
// fenêtre** — une modale en portail, ouverte par un store partagé — s'afficherait
// alors autant de fois qu'il y a de pages en mémoire, empilé, et la copie du
// dessus pourrait être celle d'une page périmée. Une page ne rend donc ses
// portails que si elle est la page visible.

const PageActive = createContext(true);

export const FournisseurPageActive = PageActive.Provider;

/** Vrai si la page est celle qu'on regarde (vrai hors d'une fenêtre). */
export function usePageActive(): boolean {
  return useContext(PageActive);
}

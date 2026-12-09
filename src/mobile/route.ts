// Le routage du client mobile tient dans l'ancre : `#/projet/42/ideation/mindmap`.
// Le bouton « retour » du téléphone remonte donc l'historique tout seul, et une
// adresse se partage ou se met en favori telle quelle.

import { useEffect, useState } from "react";

import { useRessourceStore } from "../stores/ressource";
import type { ContenuFenetre } from "../stores/windows";

export type RouteMobile =
  | { page: "liste" }
  | { page: "projet"; projetId: number; module: string | null; onglet: string | null }
  /** Ce que le bureau ouvre dans une fenêtre à part (création, scan, clone) :
   *  ici, une page. */
  | { page: "fenetre"; titre: string; contenu: ContenuFenetre };

// L'ancre d'une page « fenêtre » porte son contenu en JSON, en base64 « url » :
// le JSON contient des `/` que le découpage de l'ancre prendrait pour des
// séparateurs.
function encoder(v: unknown): string {
  let bin = "";
  for (const o of new TextEncoder().encode(JSON.stringify(v))) bin += String.fromCharCode(o);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function decoder(s: string): unknown {
  try {
    const bin = atob(s.replace(/-/g, "+").replace(/_/g, "/"));
    return JSON.parse(new TextDecoder().decode(Uint8Array.from(bin, (c) => c.charCodeAt(0))));
  } catch {
    return null;
  }
}

export function adresseFenetre(titre: string, contenu: ContenuFenetre): string {
  return `#/fenetre/${encoder({ titre, contenu })}`;
}

export function lireRoute(hash: string): RouteMobile {
  const [, page, id, module, onglet] = hash.replace(/^#/, "").split("/");
  if (page === "fenetre" && id) {
    const d = decoder(id);
    if (typeof d === "object" && d !== null && "titre" in d && "contenu" in d && typeof d.titre === "string") {
      return { page: "fenetre", titre: d.titre, contenu: d.contenu as ContenuFenetre };
    }
  }
  const projetId = Number(id);
  if (page === "projet" && Number.isInteger(projetId) && projetId > 0) {
    return { page: "projet", projetId, module: module || null, onglet: onglet || null };
  }
  return { page: "liste" };
}

export function adresseProjet(projetId: number, module?: string, onglet?: string): string {
  return ["#", "projet", projetId, module, onglet].filter((x) => x !== undefined).join("/");
}

/** Change de page. Chaque onglet visité est une entrée de l'historique : le
 *  « retour » du téléphone ramène là où l'on était, pas à la liste des projets.
 *  `remplacer` n'empile pas (une redirection, un projet disparu).
 *
 *  Une page empilée depuis l'application porte la marque `solo` dans son état
 *  d'historique, que `remplacer` conserve : c'est ce qui dit à `revenir` que
 *  l'entrée précédente est bien la nôtre. Elle garde aussi la page de chaque
 *  ressource (`stores/ressource.ts`), restaurée quand on y revient. */
export function aller(adresse: string, remplacer = false): void {
  if (!remplacer && adresse === window.location.hash) return;
  if (remplacer) history.replaceState(history.state, "", adresse);
  else history.pushState({ solo: true, pages: useRessourceStore.getState().pages }, "", adresse);
  window.dispatchEvent(new HashChangeEvent("hashchange"));
}

/** Revenir d'où l'on vient (une page « fenêtre » : création, scan). Le
 *  bouton du haut d'un projet, lui, mène **toujours** à la liste
 *  (`aller("#/")`) ; c'est le « retour » de l'appareil qui remonte
 *  l'historique. Si on y est venu depuis l'application, on remonte
 *  l'historique (le « retour » du téléphone fera pareil) ; sinon — adresse
 *  ouverte directement, page rechargée, redirection depuis le bureau — un
 *  `history.back()` quitterait Solo ou ne mènerait nulle part : on remplace. */
export function revenir(): void {
  const etat: unknown = history.state;
  if (typeof etat === "object" && etat !== null && "solo" in etat) history.back();
  else aller("#/", true);
}

export function useRouteMobile(): RouteMobile {
  const [route, setRoute] = useState(() => lireRoute(window.location.hash));
  useEffect(() => {
    const suivre = () => setRoute(lireRoute(window.location.hash));
    window.addEventListener("hashchange", suivre);
    window.addEventListener("popstate", suivre);
    return () => {
      window.removeEventListener("hashchange", suivre);
      window.removeEventListener("popstate", suivre);
    };
  }, []);
  return route;
}

// Les fenêtres du système d'exploitation : la liste des projets vit dans la
// fenêtre principale, et tout le reste (un projet, la création, le scan) s'ouvre
// dans sa propre fenêtre Windows — Alt+Tab, barre des tâches du système, un
// autre écran si l'on veut.
//
// Chaque fenêtre est une page complète de l'interface, qui se charge seule :
// son adresse dit ce qu'elle montre (`#fenetre=…`). Rien n'est partagé en
// mémoire entre deux fenêtres ; ce qui doit l'être vit dans l'agent.
//
// Dans un navigateur, le même code ouvre une fenêtre du navigateur portant le
// même nom : rouvrir le même projet y remplace l'ancre, sans recharger.
//
// C'est une capacité du client (comme les sélecteurs de fichiers) : elle parle à
// Tauri, jamais à l'agent.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { emitTo, listen } from "@tauri-apps/api/event";

import type { ContenuFenetre } from "../stores/windows";

/** Ce qu'une fenêtre seule montre : sa première page. */
export interface DemandeFenetre {
  /** Identité de la fenêtre (`projet-42`, `creation`…), aussi son nom système. */
  id: string;
  titre: string;
  contenu: ContenuFenetre;
}

const EVENEMENT_NAVIGUER = "solo:naviguer";
const CLE = "fenetre";

function dansLaFenetre(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** L'ancre est en base64 « url » : le JSON contient des `:` et des espaces
 *  qu'un nom de fenêtre ou une adresse supportent mal. */
function encoder(d: DemandeFenetre): string {
  const octets = new TextEncoder().encode(JSON.stringify(d));
  let bin = "";
  for (const o of octets) bin += String.fromCharCode(o);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function decoder(s: string): DemandeFenetre | null {
  try {
    const b64 = s.replace(/-/g, "+").replace(/_/g, "/");
    const bin = atob(b64);
    const octets = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    const d: unknown = JSON.parse(new TextDecoder().decode(octets));
    if (
      typeof d === "object" &&
      d !== null &&
      "id" in d &&
      "titre" in d &&
      "contenu" in d &&
      typeof d.id === "string" &&
      typeof d.titre === "string"
    ) {
      return d as DemandeFenetre;
    }
  } catch {
    /* ancre illisible : on retombe sur la liste */
  }
  return null;
}

function lireAncre(): DemandeFenetre | null {
  const params = new URLSearchParams(window.location.hash.replace(/^#/, ""));
  const brut = params.get(CLE);
  return brut ? decoder(brut) : null;
}

function adresse(d: DemandeFenetre): string {
  return `${window.location.origin}${window.location.pathname}#${CLE}=${encoder(d)}`;
}

/** Lue une fois, au chargement : une fenêtre ne change pas de nature. */
const FENETRE_SEULE: DemandeFenetre | null =
  typeof window === "undefined" ? null : lireAncre();

/** La fenêtre seule que cette page incarne, ou `null` pour la fenêtre
 *  principale (la liste des projets). */
export function fenetreSeule(): DemandeFenetre | null {
  return FENETRE_SEULE;
}

/** Ouvre la fenêtre système `d.id`, ou la ramène au premier plan sur la page
 *  demandée si elle est déjà ouverte (une fenêtre par projet, comme avant). */
export async function ouvrirFenetreOs(d: DemandeFenetre): Promise<void> {
  if (!dansLaFenetre()) {
    // Même nom = même fenêtre : le navigateur n'y change que l'ancre, que la
    // fenêtre écoute (`ecouterNavigation`).
    window.open(adresse(d), d.id)?.focus();
    return;
  }
  const existante = await WebviewWindow.getByLabel(d.id);
  if (existante) {
    await emitTo(d.id, EVENEMENT_NAVIGUER, d);
    await existante.unminimize();
    await existante.show();
    await existante.setFocus();
    return;
  }
  const w = new WebviewWindow(d.id, {
    // Chemin relatif = une page de l'app, servie comme la fenêtre principale
    // (Vite en dev, les fichiers embarqués en prod) et avec les mêmes droits.
    url: `index.html#${CLE}=${encoder(d)}`,
    title: `Solo — ${d.titre}`,
    width: 1280,
    height: 820,
    minWidth: 480,
    minHeight: 320,
    center: true,
    maximized: true,
    // La barre de titre est celle de Solo (onglets du module, titre, pastilles).
    decorations: false,
    shadow: true,
  });
  await new Promise<void>((ok, ko) => {
    void w.once("tauri://created", () => ok());
    void w.once("tauri://error", (e) => ko(new Error(String(e.payload))));
  });
}

/** Une fenêtre seule déjà ouverte reçoit les demandes de navigation : un autre
 *  clic sur le même projet y change de page au lieu d'ouvrir une copie. */
export function ecouterNavigation(naviguer: (d: DemandeFenetre) => void): () => void {
  // Seules les demandes qui la désignent : un écouteur Tauri reçoit aussi ce
  // qui est adressé aux autres fenêtres.
  const pourMoi = (d: DemandeFenetre | null) => {
    if (d && d.id === FENETRE_SEULE?.id) naviguer(d);
  };
  const surAncre = () => pourMoi(lireAncre());
  window.addEventListener("hashchange", surAncre);
  let arreter: (() => void) | null = null;
  let fini = false;
  if (dansLaFenetre()) {
    void listen<DemandeFenetre>(EVENEMENT_NAVIGUER, (e) => pourMoi(e.payload)).then((f) => {
      if (fini) f();
      else arreter = f;
    });
  }
  return () => {
    fini = true;
    window.removeEventListener("hashchange", surAncre);
    arreter?.();
  };
}

/** Les pastilles de la barre de titre, appliquées à la fenêtre système. */
export const fenetreCourante = {
  fermer: () => (dansLaFenetre() ? void getCurrentWindow().close() : window.close()),
  reduire: () => {
    if (dansLaFenetre()) void getCurrentWindow().minimize();
  },
  basculerAgrandie: () => {
    if (dansLaFenetre()) void getCurrentWindow().toggleMaximize();
  },
  titrer: (titre: string) => {
    document.title = titre;
    if (dansLaFenetre()) void getCurrentWindow().setTitle(titre);
  },
};

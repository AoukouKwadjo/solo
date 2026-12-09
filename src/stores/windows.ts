// Store Zustand des fenêtres de Solo.
//
// Une page de l'interface incarne UNE fenêtre : la fenêtre principale montre la
// liste des projets, et chaque autre fenêtre (un projet, la création, le scan)
// est une fenêtre du système d'exploitation, qui charge l'interface pour elle
// seule (`lib/fenetres-os.ts`). `ouvrir` un contenu qui n'est pas celui de la
// fenêtre courante ouvre donc — ou ramène au premier plan — une autre fenêtre
// système. Les pastilles de la barre de titre agissent sur la fenêtre système.
//
// Modèle « 1 fenêtre par projet » : ouvrir une autre page d'un même projet
// (fiche → parametres → git → activites → clone) NAVIGUE dans la fenêtre du
// projet (historique back/forward façon navigateur web) au lieu d'ouvrir une
// nouvelle fenêtre. Les pages projet ont un menu d'onglets dans le title bar.

import { create } from "zustand";

import { fenetreCourante, fenetreSeule, ouvrirFenetreOs } from "../lib/fenetres-os";
import { useNotificationsStore } from "./notifications";

/** Types de contenu liés à un projet (partagent UNE fenêtre `projet-<id>`).
 *  `connaissance` est une page générique paramétrée par une catégorie de
 *  connaissance (`stack`, `db`, `architecture`, `script`…). */
export type TypePageProjet =
  // La fenêtre d'un projet : navigation basse + onglets. C'est l'écran par
  // défaut à l'ouverture d'un projet.
  | "module"
  // L'écran résolu par la couche de présentation (idéation `intrafassage`) :
  // modules / pages / composants, décidés par les contextes. Devient l'écran
  // d'ouverture d'un projet ; les onglets historiques restent joignables le
  // temps que le socle s'étoffe.
  | "ecran"
  | "fiche"
  | "parametres"
  | "git"
  | "activites"
  | "audit"
  | "test"
  | "decision"
  | "connaissance"
  | "clone";

/** Étapes de la chaîne d'idéation, rendues par les onglets du module Idéation
 *  (`src/features/modules/declaration.ts`). */
export type EtapeIdee =
  | "mindmap"
  | "how-how"
  | "sitemap"
  | "priorites"
  | "taches"
  | "techno";

export type ContenuFenetre =
  | { type: "liste" }
  | { type: "scan" }
  | { type: "creation"; tagInitial?: string }
  | {
      type:
        | "ecran"
        | "fiche"
        | "parametres"
        | "git"
        | "activites"
        | "audit"
        | "test"
        | "decision"
        | "clone";
      projetId: number;
    }
  | { type: "connaissance"; projetId: number; categorie: string }
  // La fenêtre d'un projet ouvert : un module graphique et l'un de ses onglets
  // (`src/features/modules/declaration.ts`). Un seul type plutôt qu'un par
  // onglet — la structure est déclarée, elle n'a pas à être typée deux fois.
  | { type: "module"; projetId: number; module: string; onglet: string };

export type EtatFenetre = "normale" | "agrandie" | "rabattue";

/** Une page dans l'historique de navigation d'une fenêtre. */
export interface Page {
  contenu: ContenuFenetre;
  titre: string;
}

export interface FenetreInterne {
  id: string;
  /** Pile de navigation ; la page courante est `pages[curseur]`. */
  pages: Page[];
  curseur: number;
  etat: EtatFenetre;
  /** État de retour quand on restaure une fenêtre rabattue. */
  precedent: "normale" | "agrandie";
  fermable: boolean;
  x: number;
  y: number;
  z: number;
  /** Taille en mode `normale` (redimensionnable). */
  largeur: number;
  hauteur: number;
}

export const TAILLE_MIN = { largeur: 360, hauteur: 240 };
const TAILLE_DEFAUT = { largeur: 720, hauteur: 560 };

/** Page courante d'une fenêtre (raccourci lecture pour les composants). */
export function pageCourante(f: FenetreInterne): Page {
  return f.pages[f.curseur];
}

interface WindowsState {
  fenetres: FenetreInterne[];
  zMax: number;
  ouvrir: (titre: string, contenu: ContenuFenetre) => void;
  fermer: (id: string) => void;
  rabattre: (id: string) => void;
  agrandir: (id: string) => void;
  focus: (id: string) => void;
  deplacer: (id: string, x: number, y: number) => void;
  redimensionner: (id: string, largeur: number, hauteur: number) => void;
  naviguer: (id: string, sens: -1 | 1) => void;
}

// Identité stable d'une fenêtre. Les contenus liés à un projet partagent UNE
// seule fenêtre (`projet-<id>`) : ouvrir un autre y navigue.
function idDe(contenu: ContenuFenetre): string {
  switch (contenu.type) {
    case "liste":
      return "liste";
    case "scan":
      return "scan";
    case "creation":
      return "creation";
    default:
      // Toute page projet (fiche/parametres/git/activites/clone) partage la
      // fenêtre du projet.
      return `projet-${contenu.projetId}`;
  }
}

function memeContenu(a: ContenuFenetre, b: ContenuFenetre): boolean {
  if (a.type !== b.type) return false;
  if ("projetId" in a && "projetId" in b && a.projetId !== b.projetId)
    return false;
  // Deux pages `connaissance` ne sont identiques que pour la même catégorie.
  if (a.type === "connaissance" && b.type === "connaissance")
    return a.categorie === b.categorie;
  // Deux pages `module` ne sont identiques que pour le même onglet : sans ça,
  // changer d'onglet ne laisserait aucune trace dans l'historique de la fenêtre.
  if (a.type === "module" && b.type === "module")
    return a.module === b.module && a.onglet === b.onglet;
  return true;
}

// Fenêtre de base : la liste des projets, épinglée, plein écran, non fermable.
const FENETRE_LISTE: FenetreInterne = {
  id: "liste",
  pages: [{ contenu: { type: "liste" }, titre: "Projets" }],
  curseur: 0,
  etat: "agrandie",
  precedent: "agrandie",
  fermable: false,
  x: 0,
  y: 0,
  z: 11,
  ...TAILLE_DEFAUT,
};

/** Le client web (la PWA, l'app du téléphone) n'a pas de fenêtres : il
 *  **navigue**. Sa coquille se branche ici, et les mêmes appels — « ouvrir la
 *  création », « fermer l'assistant » — y deviennent des changements de page.
 *  Aucun composant n'a ainsi à savoir dans quel client il tourne. */
export interface NavigateurPages {
  ouvrir: (titre: string, contenu: ContenuFenetre) => void;
  fermer: () => void;
}

let navigateur: NavigateurPages | null = null;

export function brancherNavigateur(n: NavigateurPages | null): void {
  navigateur = n;
}

/** La fenêtre système que cette page incarne : `null` = la fenêtre principale. */
const SEULE = fenetreSeule();

/** Identité de la fenêtre courante. */
export const ID_FENETRE_COURANTE = SEULE ? SEULE.id : "liste";

const INITIALE: FenetreInterne = SEULE
  ? {
      id: SEULE.id,
      pages: [{ contenu: SEULE.contenu, titre: SEULE.titre }],
      curseur: 0,
      etat: "agrandie",
      precedent: "agrandie",
      fermable: true,
      x: 0,
      y: 0,
      z: 11,
      ...TAILLE_DEFAUT,
    }
  : FENETRE_LISTE;

/** Les fenêtres système en cours d'ouverture depuis celle-ci. Fermer la fenêtre
 *  courante les attend : sinon « ouvrir le projet créé, puis fermer
 *  l'assistant » tuerait la page avant que l'ouverture ait été demandée. */
const ouvertures = new Set<Promise<void>>();

/** Est-ce la fenêtre que cette page incarne ? Ses pastilles pilotent alors la
 *  fenêtre système. */
function estCourante(id: string): boolean {
  return SEULE !== null && id === SEULE.id;
}

export const useWindowsStore = create<WindowsState>((set, get) => ({
  fenetres: [INITIALE],
  zMax: 11,

  ouvrir: (titre, contenu) => {
    if (navigateur) {
      navigateur.ouvrir(titre, contenu);
      return;
    }
    const id = idDe(contenu);
    // Un autre contenu que celui de cette fenêtre : une autre fenêtre système.
    if (id !== ID_FENETRE_COURANTE) {
      const p = ouvrirFenetreOs({ id, titre, contenu })
        .catch((e) =>
          useNotificationsStore
            .getState()
            .notifier(`Impossible d'ouvrir la fenêtre « ${titre} » : ${String(e)}`, "erreur"),
        )
        .finally(() => ouvertures.delete(p));
      ouvertures.add(p);
      return;
    }
    const z = get().zMax + 1;
    const existante = get().fenetres.find((f) => f.id === id);
    if (existante) {
      set((s) => ({
        zMax: z,
        fenetres: s.fenetres.map((f) => {
          if (f.id !== id) return f;
          const etat = f.etat === "rabattue" ? f.precedent : f.etat;
          // Déjà sur ce contenu : simple mise au premier plan.
          if (memeContenu(pageCourante(f).contenu, contenu)) {
            return { ...f, etat, z };
          }
          // Navigation : on tronque le « forward » et on empile la page.
          const pages = [...f.pages.slice(0, f.curseur + 1), { contenu, titre }];
          return { ...f, pages, curseur: pages.length - 1, etat, z };
        }),
      }));
    }
  },

  fermer: (id) => {
    if (navigateur) {
      navigateur.fermer();
      return;
    }
    if (estCourante(id)) {
      void Promise.allSettled([...ouvertures]).then(() => fenetreCourante.fermer());
      return;
    }
    set((s) => ({ fenetres: s.fenetres.filter((f) => !(f.id === id && f.fermable)) }));
  },

  rabattre: (id) => {
    if (estCourante(id)) {
      fenetreCourante.reduire();
      return;
    }
    set((s) => {
      const fenetres = s.fenetres.map((f) => {
        if (f.id !== id) return f;
        const precedent: "normale" | "agrandie" =
          f.etat === "agrandie"
            ? "agrandie"
            : f.etat === "normale"
              ? "normale"
              : f.precedent;
        return { ...f, precedent, etat: "rabattue" as const };
      });
      return { fenetres };
    });
  },

  agrandir: (id) => {
    if (estCourante(id)) {
      fenetreCourante.basculerAgrandie();
      return;
    }
    const z = get().zMax + 1;
    set((s) => ({
      zMax: z,
      fenetres: s.fenetres.map((f) =>
        f.id === id
          ? { ...f, etat: f.etat === "agrandie" ? "normale" : "agrandie", z }
          : f,
      ),
    }));
  },

  focus: (id) => {
    const z = get().zMax + 1;
    set((s) => ({
      zMax: z,
      fenetres: s.fenetres.map((f) => (f.id === id ? { ...f, z } : f)),
    }));
  },

  deplacer: (id, x, y) =>
    set((s) => ({
      fenetres: s.fenetres.map((f) => (f.id === id ? { ...f, x, y } : f)),
    })),

  redimensionner: (id, largeur, hauteur) =>
    set((s) => ({
      fenetres: s.fenetres.map((f) =>
        f.id === id
          ? {
              ...f,
              largeur: Math.max(TAILLE_MIN.largeur, largeur),
              hauteur: Math.max(TAILLE_MIN.hauteur, hauteur),
            }
          : f,
      ),
    })),

  naviguer: (id, sens) =>
    set((s) => ({
      fenetres: s.fenetres.map((f) => {
        if (f.id !== id) return f;
        const curseur = Math.min(
          Math.max(f.curseur + sens, 0),
          f.pages.length - 1,
        );
        return { ...f, curseur };
      }),
    })),
}));

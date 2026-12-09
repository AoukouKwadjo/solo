// Descripteur des onglets d'un projet, partagé par le menu d'onglets du title bar
// (FenetreInterne) et le routeur de contenu (WindowsLayer). Source unique pour
// l'ordre et les libellés. Les onglets fixes (Fiche, Paramètres) sont toujours
// présents ; les autres sont **dynamiques** : un onglet par grande catégorie de
// connaissance réellement ingérée dans `.solo/` (git, activité, stack, db…).

import type { ContenuFenetre, TypePageProjet } from "../../stores/windows";

const TYPES_PAGE_PROJET: TypePageProjet[] = [
  "ecran",
  "fiche",
  "parametres",
  "git",
  "activites",
  "audit",
  "test",
  "decision",
  "connaissance",
  "clone",
];

/** true si le type de contenu est une page liée à un projet. */
export function estPageProjet(type: string): type is TypePageProjet {
  return (TYPES_PAGE_PROJET as string[]).includes(type);
}

/** Catégorie de connaissance d'un élément = 1er segment du `type_code`
 *  (`stack-technologie` → `stack`, `git-branchs` → `git`, `activite` → `activite`). */
export function categorieDe(typeCode: string): string {
  return typeCode.split("-")[0];
}

// Grandes catégories affichables comme onglet, dans l'ordre. `git` et `activite`
// ont une page dédiée ; les autres passent par la page générique `connaissance`.
const CATEGORIES: { code: string; titre: string }[] = [
  { code: "git", titre: "Git" },
  { code: "activite", titre: "Activités" },
  { code: "audit", titre: "Audit" },
  { code: "test", titre: "Tests" },
  { code: "stack", titre: "Stack" },
  { code: "db", titre: "Base de données" },
  { code: "architecture", titre: "Architecture" },
  { code: "script", titre: "Scripts" },
];

// Catégories sans onglet propre (déjà couvertes par la Fiche / non pertinentes).
const EXCLUES = new Set(["fiche", "assets"]);

export function titreCategorie(code: string): string {
  return CATEGORIES.find((c) => c.code === code)?.titre ?? code;
}

/** Catégories présentes dans la connaissance, dans l'ordre de `CATEGORIES`. */
export function categoriesPresentes(typeCodes: string[]): string[] {
  const presentes = new Set(typeCodes.map(categorieDe));
  return CATEGORIES.filter(
    (c) => presentes.has(c.code) && !EXCLUES.has(c.code),
  ).map((c) => c.code);
}

/** Contenu de fenêtre pour une catégorie (page dédiée pour git/activite). */
export function contenuCategorie(code: string, projetId: number): ContenuFenetre {
  if (code === "git") return { type: "git", projetId };
  if (code === "activite") return { type: "activites", projetId };
  if (code === "audit") return { type: "audit", projetId };
  if (code === "test") return { type: "test", projetId };
  return { type: "connaissance", projetId, categorie: code };
}

export interface OngletProjet {
  cle: string;
  titre: string;
  contenu: (projetId: number) => ContenuFenetre;
  actif: (c: ContenuFenetre) => boolean;
}

const ONGLETS_FIXES: OngletProjet[] = [
  {
    // L'écran résolu par la couche de présentation. En tête, et par défaut :
    // c'est lui qui remplace le concept « fiche + onglets » abandonné par
    // l'idéation `intrafassage`. Les onglets historiques restent en dessous le
    // temps que le socle de présentation couvre ce qu'ils montrent.
    cle: "ecran",
    titre: "Écran",
    contenu: (id) => ({ type: "ecran", projetId: id }),
    actif: (c) => c.type === "ecran",
  },
  {
    cle: "fiche",
    titre: "Fiche",
    contenu: (id) => ({ type: "fiche", projetId: id }),
    actif: (c) => c.type === "fiche",
  },
  {
    // Onglet **fixe** et non dérivé de la connaissance : la couche décision ne
    // vit pas dans `.solo/`, elle vit en base. Un projet sans aucun fichier a
    // quand même des questions à poser.
    cle: "decision",
    titre: "Décision",
    contenu: (id) => ({ type: "decision", projetId: id }),
    actif: (c) => c.type === "decision",
  },
  {
    cle: "parametres",
    titre: "Paramètres",
    contenu: (id) => ({ type: "parametres", projetId: id }),
    actif: (c) => c.type === "parametres",
  },
];

/** Onglets du title bar : fixes (Fiche, Paramètres) + un onglet par catégorie
 *  de connaissance présente. */
export function ongletsProjet(categories: string[]): OngletProjet[] {
  const dyn = categories.map<OngletProjet>((code) => ({
    cle: `cat-${code}`,
    titre: titreCategorie(code),
    contenu: (id) => contenuCategorie(code, id),
    actif: (c) =>
      code === "git"
        ? c.type === "git"
        : code === "activite"
          ? c.type === "activites"
          : code === "audit"
            ? c.type === "audit"
            : code === "test"
              ? c.type === "test"
              : c.type === "connaissance" && c.categorie === code,
  }));
  return [...ONGLETS_FIXES, ...dyn];
}

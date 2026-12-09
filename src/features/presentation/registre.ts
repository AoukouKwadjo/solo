import { lazy, type ComponentType, type LazyExoticComponent } from "react";
import type { Montre, Retenu } from "./types";

// La correspondance nom → composant — tâche `intra-composant-nomme`.
//
// « Réduire le branchement de quarante cas à ce qu'il aurait toujours dû être :
// une table de correspondance entre un nom de cible et un composant. Le client
// cesse de choisir ; il exécute un choix déjà fait, exactement comme un agent
// exécute un verbe que le cœur a nommé sans savoir comment il sera rendu. »
//
// ## Ce que ce fichier n'a pas le droit de contenir
//
// Aucun `if`, aucun `switch`, aucune comparaison de genre, de coût ou de moment.
// Ce sont des **décisions**, et elles ont toutes été prises dans le cœur. Ce qui
// reste ici est une lecture de table.
//
// C'est la seule action de sa cascade qui **retire** du code : le `switch` de
// quarante cas de `RenduElement.tsx` n'a plus à décider.
//
// ## Pourquoi des imports dynamiques
//
// Parce qu'une vue est *résolue* puis *chargée*. Sans ça, ouvrir un projet
// chargerait mermaid, React Flow et tout le reste d'un coup — sur la machine
// d'un développeur seul, c'est exactement ce que `intra-resolution-gardee`
// cherchait à éviter, au niveau du réseau plutôt que du calcul.

/** Ce que reçoit tout composant de rendu. Aucune décision, que des données. */
export interface ProprietesCible {
  projetId: number;
  /** Le sous-arbre résolu pour ce sujet. */
  arbre: Retenu;
  /** Le composant tel que le cœur l'a jugé — cran, charge, raison de la descente. */
  montre: Montre;
}

type Cible = LazyExoticComponent<ComponentType<ProprietesCible>>;

/**
 * La table. Une entrée par nom de cible déclaré dans `vue.cible`.
 *
 * Ajouter une représentation, c'est une ligne en base **et** une ligne ici. La
 * seconde est le contrat que le cœur ne peut pas tenir tout seul : il nomme, il
 * ne rend pas.
 */
export const CIBLES: Record<string, Cible> = {
  // ── Formes brutes ────────────────────────────────────────────────────────
  "tableau-questions": lazy(() => import("./cibles/TableauQuestions")),
  "tableau-recettes": lazy(() => import("./cibles/TableauRecettes")),
  "tableau-memoire": lazy(() => import("./cibles/TableauMemoire")),
  "tableau-activite": lazy(() => import("./cibles/TableauActivite")),
  "tableau-branches": lazy(() => import("./cibles/TableauBranches")),
  "tableau-assets": lazy(() => import("./cibles/TableauAssets")),
  "tableau-anomalies": lazy(() => import("./cibles/TableauAnomalies")),

  // ── Valeurs ──────────────────────────────────────────────────────────────
  "compte-questions": lazy(() => import("./cibles/CompteQuestions")),
  "compte-recettes": lazy(() => import("./cibles/CompteRecettes")),
  "carte-stat-depot": lazy(() => import("./cibles/CarteStatDepot")),

  // ── Synthèses ────────────────────────────────────────────────────────────
  "resume-memoire": lazy(() => import("./cibles/ResumeMemoire")),

  // ── Visualisation — la plus lourde, et donc la plus utilement paresseuse ──
  "carte-graphe": lazy(() => import("./cibles/CarteGraphe")),
};

/**
 * Le composant portant ce nom, ou `undefined`.
 *
 * `undefined` n'est **pas** une erreur d'affichage : c'est une déclaration que
 * ce client ne sait pas servir, et l'appelant descend d'un cran plutôt que de
 * montrer du vide. Le masquage est aboli côté cœur ; il ne doit pas revenir par
 * la porte du client.
 */
export function cible(nom: string): Cible | undefined {
  return CIBLES[nom];
}

/** Les noms que ce client sait rendre. Sert à la vérification de parité. */
export function nomsConnus(): string[] {
  return Object.keys(CIBLES).sort();
}

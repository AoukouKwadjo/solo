// Les quatre modèles du module Diagrammes — **une** forme par diagramme, quelle
// que soit sa source.
//
// Deux sources produisent ces modèles :
//   - le fichier qu'une commande a écrit (`.solo/diagramme/<type>/<x>.md`, bloc
//     `::: cas-utilisation`, `::: mct`, `::: sequence` ou `::: mcd`) — il passe
//     toujours en premier ;
//   - une **dérivation** déterministe de ce que le projet sait déjà (workflows,
//     actions retenues, `db/db.md`), quand aucun fichier n'existe.
//
// Le rendu (`mermaid.ts`) ne sait pas d'où vient un modèle : c'est ce qui
// garantit qu'un diagramme dérivé et un diagramme écrit se lisent pareil.

export type TypeDiagramme = "cas-utilisation" | "mct" | "sequence" | "mcd";

export interface Acteur {
  code: string;
  nom: string;
  /** `humain` (défaut) ou `systeme` — un système externe se dessine autrement. */
  type?: string;
}

export interface CasUtilisation {
  code: string;
  nom: string;
  acteurs: string[];
  inclut?: string[];
  etend?: string[];
}

export interface ModeleCasUtilisation {
  systeme: string;
  acteurs: Acteur[];
  cas: CasUtilisation[];
}

/** MCT (Merise) : des événements déclenchent des opérations, qui en émettent
 *  d'autres. Un événement émis par une opération peut en déclencher une autre —
 *  c'est ce qui enchaîne le traitement. */
export interface Evenement {
  code: string;
  nom: string;
  /** Vient de l'extérieur du périmètre dessiné. */
  externe?: boolean;
}

export interface Resultat {
  evenement: string;
  /** Règle d'émission (« si accepté »). Absente : émis toujours. */
  condition?: string;
}

export interface Operation {
  code: string;
  nom: string;
  declencheurs: string[];
  /** Synchronisation des déclencheurs : `ET` (tous) ou `OU` (l'un d'eux). */
  synchro?: "ET" | "OU";
  resultats: Resultat[];
}

export interface ModeleMct {
  evenements: Evenement[];
  operations: Operation[];
}

export interface Participant {
  code: string;
  nom: string;
  type?: string;
}

export type ElementSequence =
  | { genre: "message"; de: string; vers: string; texte: string; retour?: boolean }
  | { genre: "note"; sur: string[]; texte: string };

export interface ModeleSequence {
  participants: Participant[];
  elements: ElementSequence[];
}

export interface Attribut {
  nom: string;
  type?: string;
  /** Identifiant de l'entité. */
  cle?: boolean;
}

export interface Entite {
  nom: string;
  attributs: Attribut[];
}

/** Une patte d'association : l'entité et sa cardinalité Merise (`0,n`…), lue
 *  du côté de l'entité — combien de fois une occurrence y participe. */
export interface Patte {
  entite: string;
  cardinalite: string;
}

export interface Association {
  nom: string;
  pattes: Patte[];
  attributs?: Attribut[];
}

export interface ModeleMcd {
  entites: Entite[];
  associations: Association[];
}

export type Modele =
  | { type: "cas-utilisation"; modele: ModeleCasUtilisation }
  | { type: "mct"; modele: ModeleMct }
  | { type: "sequence"; modele: ModeleSequence }
  | { type: "mcd"; modele: ModeleMcd }
  /** Un fichier dédié peut aussi porter directement du Mermaid (`::: diagramme`). */
  | { type: "brut"; mermaid: string };

/** Un diagramme prêt à afficher, et ce qui dit d'où il vient. */
export interface Candidat {
  /** Identité stable dans la liste (sert au sélecteur). */
  cle: string;
  libelle: string;
  origine: "fichier" | "derive";
  /** Pour un dérivé : de quoi (« workflow intra-th-contexte »). Pour un
   *  fichier : son chemin dans `.solo/`. */
  source: string;
  /** La prose qui accompagne le diagramme (titre + analyse du fichier, ou
   *  l'explication de la dérivation). */
  description: string;
  modele: Modele;
  /** Pour un fichier : la source qu'il remplace (`workflow: <cle>` en
   *  front-matter), afin que le dérivé correspondant s'efface. */
  remplace?: string;
}

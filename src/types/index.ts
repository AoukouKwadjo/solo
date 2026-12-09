// Types partagés côté front, miroir (via serde) des structs Rust et des tables
// de .claude/design/data-model.md.

export type EtatProjet =
  | "candidat"
  | "actif"
  | "en_pause"
  | "termine"
  | "archive";

export interface Projet {
  id: number;
  /** Identité opaque et immuable, attribuée à l'entrée (`archi-id-interne`).
   *  `id` n'est qu'un compteur local au magasin ; c'est `uid` qui voyage. */
  uid: string;
  nom: string;
  chemin: string;
  type: string | null;
  etat: EtatProjet;
  source_detection: "scan" | "manuel";
  description: string | null;
  derniere_activite_le: string | null;
  cree_le: string;
  maj_le: string;
  /** Dossier d'organisation du bureau (`null` = racine). */
  dossier_id: number | null;
}

/** Dossier d'organisation du bureau — hiérarchie via `parent_id`. */
export interface Dossier {
  id: number;
  nom: string;
  parent_id: number | null;
  ordre: number | null;
  cree_le: string;
  /** `masque` : le dossier « Masqué », qui appartient à Solo. */
  role: string | null;
}

export interface NouveauProjet {
  nom: string;
  chemin: string;
  type?: string | null;
  description?: string | null;
}

export interface ModifProjet {
  nom?: string | null;
  type?: string | null;
  description?: string | null;
  etat?: EtatProjet | null;
}

export interface Tag {
  id: number;
  libelle: string;
  categorie: string | null;
}

export interface ResultatCommande {
  code: number;
  stdout: string;
  stderr: string;
}

/** Un bloc d'une version passée d'un fichier `.solo/` (`versions_fiche`). */
export interface NoeudVersion {
  type_code: string;
  cle: string | null;
  props: unknown;
  corps: string;
  enfants: NoeudVersion[];
}

/** Une version de `.solo/fiche.md` : ce qu'elle contenait à une synchronisation. */
export interface VersionFiche {
  /** 1 = la plus ancienne retrouvée. */
  numero: number;
  ingestion_id: number;
  recue_le: string;
  /** La plus récente, celle de la connaissance actuelle. */
  actuelle: boolean;
  props: unknown;
  corps: string;
  enfants: NoeudVersion[];
  /** Le texte du fichier : ce dont une modification part. */
  texte: string;
}

export interface ElementConnaissance {
  id: number;
  /** Identité opaque et immuable, attribuée à l'entrée (`archi-id-interne`). */
  uid: string;
  parent_id: number | null;
  type_code: string;
  cle: string | null;
  /** JSON `{ props, corps }`. */
  valeur: string;
  /** Canal d'entrée (`fichier`, `saisie`, …) — attribut ordinaire, modifiable,
   *  contrairement à `uid` (`archi-id-provenance`). */
  source: string;
  /** Repère opaque propre à la source. `null` est normal : une saisie n'a rien
   *  à repérer. Ne jamais l'interpréter côté interface. */
  repere_origine: string | null;
  /** Date de première entrée (une ré-ingestion ne la change pas). */
  entre_le: string;
  ordre: number | null;
}

export interface CommandeSquelette {
  cmd: string;
  code?: string | null;
}

/** Infos passées au scaffolding de création (`.solo/` + `.claude/`). */
export interface InfosSquelette {
  nom: string;
  chemin: string;
  type?: string | null;
  description?: string | null;
  commandes: CommandeSquelette[];
}

/** Présence des dossiers de guidage d'un projet. */
export interface EtatSquelette {
  solo: boolean;
  claude: boolean;
}

/** L'état d'une session de terminal (`runner::sessions`). */
export type EtatSession =
  | { etat: "encours" }
  | { etat: "terminee"; code: number }
  | { etat: "arretee" }
  | { etat: "echec"; message: string };

/** Une commande lancée dont l'agent garde la sortie, sans ses lignes. */
export type SessionTerminal = EtatSession & {
  id: number;
  titre: string;
  commande: string;
  cwd: string | null;
  /** Millisecondes depuis l'époque Unix. */
  debut: number;
  /** Rang de la prochaine ligne. */
  suivant: number;
};

export interface LigneTerminal {
  rang: number;
  flux: "sortie" | "erreur" | "info";
  texte: string;
}

/** Ce qui est arrivé depuis un rang. */
export type LectureSession = EtatSession & {
  lignes: LigneTerminal[];
  suivant: number;
  /** Des lignes plus anciennes ont été perdues (tampon plein). */
  tronque: boolean;
};

/** Ce qu'une mise à jour des gabarits fait d'un fichier de `.claude/`. */
export type EtatGabarit = "ajoute" | "remplace" | "identique";

/** Un fichier de gabarit, chemin relatif à `.claude/`. */
export interface FichierGabarit {
  chemin: string;
  etat: EtatGabarit;
}

/** Une colonne de tableur et le concept qu'elle alimente. */
export interface ColonneTableur {
  colonne: string;
  vers: string;
}

/** Déclaration d'import d'une feuille délimitée (`archi-source-tableur`).
 *  Rien n'est deviné : ce qui n'est pas déclaré n'entre pas. */
export interface MappingTableur {
  /** Type des éléments produits — un par ligne. */
  type_code: string;
  /** Séparateur de colonnes ; `,` par défaut. */
  separateur?: string | null;
  /** Colonne servant de désignation lisible (facultative). */
  colonne_cle?: string | null;
  /** Colonne devenant le corps de l'élément. */
  colonne_corps?: string | null;
  colonnes: ColonneTableur[];
}

/** Résultat d'un import : éléments entrés, écarts consignés en anomalies. */
export interface ImportTableur {
  elements: number;
  ecarts: number;
}

/** Un membre d'un lot composite. `references` vise des `nom` du même lot. */
export interface MembreComposite {
  nom: string;
  type_code?: string | null;
  contenu?: string;
  props?: unknown;
  references?: string[];
}

/** Un ensemble cohésif entrant en une fois (`archi-entree-composite`). Les
 *  membres sont désignés `<nom du lot>/<nom du membre>` : le préfixe **est**
 *  l'espace de noms, deux lots ne peuvent pas se marcher dessus. */
export interface LotComposite {
  nom: string;
  type_code?: string | null;
  description?: string;
  membres: MembreComposite[];
}

/** Résultat d'une entrée composite. */
export interface EntreeComposite {
  elements: number;
  liens: number;
}

/** Un ingrédient exigé par une recette. */
export interface Ingredient {
  concept: string;
  /** Un ingrédient facultatif se constate absent sans empêcher de commencer. */
  requis?: boolean;
  ordre?: number;
}

/** Une recette : un nom, ce qu'elle exige, ce qu'elle produit
 *  (`archi-recette`). Elle déclare et se compare ; elle n'exécute pas encore —
 *  l'enchaînement suppose le registre fermé de verbes. */
export interface Recette {
  id: number;
  uid: string;
  code: string;
  libelle: string | null;
  description: string | null;
  produit: string;
  actif: number;
  ingredients: Ingredient[];
}

/** Le constat, pour un projet : trois listes de codes et deux booléens qui en
 *  découlent. Aucune interprétation — c'est une soustraction. */
export interface EtatRecette {
  recette: string;
  produit: string;
  presents: string[];
  manquants: string[];
  manquants_facultatifs: string[];
  prete: boolean;
  produit_connu: boolean;
}

/** Une valeur connue d'un projet, et d'où elle vient. */
export interface ValeurMemoire {
  id: number;
  uid: string;
  projet_id: number;
  concept: string;
  valeur: string;
  origine: string;
  maj_le: string;
}

/** Une demande faite à un humain (`archi-questions`). Répondre range la réponse
 *  en mémoire : elle devient un ingrédient présent comme un autre. */
export interface Sollicitation {
  id: number;
  uid: string;
  projet_id: number;
  concept: string;
  libelle: string;
  /** `question` (on ne sait pas) ou `proposition` (on croit savoir). */
  genre: string;
  proposee: string | null;
  /** `ouverte` · `repondue` · `refusee`. */
  statut: string;
  reponse: string | null;
  recette: string | null;
  /** Demandes du même passage et regroupables : même code — trois manques,
   *  une demande (`archi-champs-sollicitation`). */
  groupe: string | null;
  /** 1 si « pas maintenant » est acceptable pour celle-ci. */
  reportable: number;
  /** 1 si ce qui suivra est défaisable : on propose au lieu de faire confirmer. */
  reversible: number;
  /** Comment la réponse se vérifie : `texte` · `choix` · `echelle` · `booleen`
   *  · `fichiers`. Vocabulaire **fermé** — chaque format suppose une manière de
   *  vérifier la réponse (`archi-reponse-fichiers`). Le client rend le format,
   *  il ne le valide pas : la vérification vit dans le cœur, à la pose **et** à
   *  la réponse. */
  format: string | null;
  /** Les options d'un format `choix`, séparées par `|`. */
  options: string | null;
  cree_le: string;
}

/** Une voie déclarée pour obtenir un concept, et ce qu'elle coûte. */
export interface Fournisseur {
  id: number;
  uid: string;
  concept: string;
  genre: string;
  cible: string | null;
  cout_machine: number;
  cout_attention: number;
  actif: number;
  /** Les quatre drapeaux déclarés (`archi-champs-sollicitation`). */
  reportable: number;
  regroupable: number;
  moment_opportun: string | null;
  reversible: number;
}

/** Ce qu'il faudrait faire pour un ingrédient. */
export interface Piste {
  concept: string;
  connu: boolean;
  voies: Fournisseur[];
  /** Si une voie est une **recette**, ce qu'il faudrait pour elle
   *  (`archi-recette-fournisseur`) : le demandeur ignore s'il obtiendra une
   *  valeur stockée, une recette, une question ou un calcul. */
  sous_plan: PlanRecette | null;
}

/** Ce qui manque à une recette, et par où l'obtenir. N'exécute rien. */
export interface PlanRecette {
  recette: string;
  produit: string;
  prete: boolean;
  /** Le moment auquel ce plan a été établi — porté par le plan pour que ce qui
   *  s'en sert ne puisse pas en supposer un autre. */
  moment: "repos" | "execution";
  pistes: Piste[];
  impasses: string[];
  /** La composition a été arrêtée avant d'avoir tout déplié (profondeur ou
   *  cycle). Dit explicitement : un plan tronqué en silence se lit comme un
   *  plan complet. */
  tronque: boolean;
}

/** Une instruction prête à l'emploi, fabriquée depuis le contexte
 *  (`archi-prompt`). Solo **assemble**, il ne rédige pas : le texte est une pure
 *  fonction de la base, et il déclare lui-même son format de retour. */
export interface Instruction {
  texte: string;
  /** Les concepts attendus en retour — les seuls que « ranger » acceptera. */
  vises: string[];
  recette: string;
}

/** Ce qu'une réponse a produit : ce qui est entré, ce qui a été ignoré (et
 *  consigné en anomalies). */
export interface Rangement {
  ranges: string[];
  ignorees: string[];
}

/** Ce qu'une étape a réellement fait, arguments résolus. */
export interface EtapeExecutee {
  verbe: string;
  detail: string;
  sortie: string | null;
}

/** Ce qu'une exécution a produit. `a_confirmer` non vide **et** `etapes` vide =
 *  il manquait la confirmation, et **rien n'a été fait** (`security.md` §6). */
export interface RapportExecution {
  recette: string;
  produit: string;
  etapes: EtapeExecutee[];
  a_confirmer: string[];
  produit_ecrit: string | null;
}

/** Un concept du vocabulaire contrôlé (`archi-concept-vocabulaire`). Une ligne
 *  du registre `concept` : créer un concept est un acte délibéré, jamais un
 *  effet de bord de la frappe. */
export interface Concept {
  id: number;
  uid: string;
  registre: string;
  code: string;
  libelle: string | null;
  description: string | null;
  ordre: number;
  actif: number;
}

export interface ProjetDetecte {
  nom: string;
  chemin: string;
  type: string | null;
  deja_gere: boolean;
  /** Le dossier contient un `.solo/` (connaissance ingérée à l'import). */
  a_solo: boolean;
}

export interface ImportProjet {
  nom: string;
  chemin: string;
  type?: string | null;
}

export interface ProjetAvecTags extends Projet {
  /** Data URL de l'icône courante (média `icone`), `null` = repli glyphe. */
  image: string | null;
  tags: Tag[];
  /** Dossiers de bureau où le projet est rangé (N-N). Vide = posé à la racine. */
  dossier_ids: number[];
  /** Dernière modification : la ligne du projet, sa connaissance ou son
   *  activité, la plus récente. Les listes se trient dessus. */
  modifie_le: string;
  /** Genres d'accès déclarés dans `.solo/acces.md` (`web`, `android`…),
   *  distincts, triés. */
  acces: string[];
  /** Hôte du dépôt distant (`github.com`), jamais l'adresse entière. */
  depot: string | null;
  /** Appareils jumelés, non révoqués, qui ont ouvert ce projet. */
  appareils: string[];
}

/** Connexion à la base d'un projet (audit) — issue de la connaissance `.solo/db/`. */
export interface ConnexionBd {
  host?: string | null;
  port?: number | null;
  user?: string | null;
  password?: string | null;
  base: string;
}

export interface TableAudit {
  nom: string;
  lignes: number;
}

export interface ColonneAudit {
  table: string;
  colonne: string;
  type_sql: string;
  nullable: boolean;
  cle: string;
  /** Date du dernier changement (apparition/type), depuis l'historique. */
  modifie_le?: string | null;
}

/** Une modification de structure détectée entre deux snapshots. */
export interface EvenementAudit {
  capture_le: string;
  ajouts: string[];
  suppressions: string[];
  modifications: string[];
}

/** Audit de la structure réelle d'une base + historique des changements. */
export interface AuditBd {
  tables: TableAudit[];
  colonnes: ColonneAudit[];
  historique: EvenementAudit[];
}

/** Métadonnées d'un secret du vault (jamais la valeur). */
export interface SecretMeta {
  id: number;
  projet_id: number;
  cle: string;
  libelle: string | null;
  maj_le: string;
  /** Ne sort jamais de la machine, même scellée pour un téléphone. */
  machine_seulement: boolean;
}

export interface Media {
  id: number;
  projet_id: number | null;
  collection: string;
  nom: string;
  mime: string;
  taille: number;
  /** Contenu en data URL base64. */
  contenu: string;
  cree_le: string;
}

/** Un appareil jumelé (téléphone), qui joint l'agent par Tailscale avec son
 *  propre jeton — jamais montré ici : la base n'en garde que l'empreinte. */
export interface Appareil {
  id: number;
  nom: string;
  cree_le: string;
  vu_le: string | null;
  revoque_le: string | null;
}

/** L'app Android construite (`npm run mobile:apk`), que la porte réseau sert. */
export interface ApkMobile {
  /** `http://<ip Tailscale>:47821/solo.apk`, si Tailscale tourne. */
  adresse: string | null;
  taille: number;
  /** Date de construction, en millisecondes. */
  modifie: number | null;
}

/** Un geste proposé par un appareil, en attente de confirmation sur la machine
 *  (`solo_core::commande_attente`). */
export interface CommandeEnAttente {
  id: number;
  appareil_id: number | null;
  appareil: string;
  projet_id: number | null;
  commande: string;
  /** Les arguments en JSON — exactement ce qui sera exécuté. */
  arguments: string;
  libelle: string;
  capacite: string;
  statut: "a-confirmer" | "refusee" | "executee" | "echouee";
  resultat: string;
  cree_le: string;
  decide_le: string | null;
}

export interface FileCommandes {
  commandes: CommandeEnAttente[];
  a_confirmer: number;
}

/** Ce que « Mes appareils » affiche. */
export interface ListeAppareils {
  appareils: Appareil[];
  tailscale: string | null;
  apk: ApkMobile | null;
}

/** Ce que le déploiement d'agent joint sait faire (tâche `archi-capacites`).
 *  Annoncé par le service, jamais supposé par le client. */
export interface CapacitesAgent {
  deploiement: "machine" | "en-ligne" | "appareil";
  /** Exécuter une commande sur la machine. */
  runner: boolean;
  /** Lire et écrire des secrets déchiffrés. */
  coffre: boolean;
  /** Parcourir l'arborescence de fichiers de la machine. */
  disque: boolean;
}

/** Une entrée d'un dossier parcouru à distance. */
export interface EntreeDisque {
  nom: string;
  chemin: string;
  dossier: boolean;
}

/** Le contenu d'un dossier, et de quoi remonter. */
export interface Parcours {
  /** Chemin courant ; vide = la liste des racines. */
  chemin: string;
  parent: string | null;
  entrees: EntreeDisque[];
}

// ── Personas (module Persona) ────────────────────────────────────────────────
// Miroir de `solo_core::personas` : la structure d'un rapport de personas, lue
// telle qu'elle est écrite — Solo ne complète aucun champ absent.

export interface ChampPersona {
  cle: string;
  valeur: string;
}

export interface FichePersona {
  /** `P1`, `P12`… — les analyses citent les personas par ce code. */
  code: string;
  nom: string;
  role: string;
  /** Niveau de preuve déclaré (`A`, `B`, `C`), `null` s'il ne l'est pas. */
  preuve: string | null;
  note: string | null;
  groupe: string | null;
  resume: string;
  champs: ChampPersona[];
  citations: string[];
  corps: string;
}

export interface RapportPersonas {
  titre: string;
  chapo: string;
  fiches: FichePersona[];
  sections: { titre: string; corps: string }[];
}

export interface CorpusPersonas {
  /** `connaissance` = ingéré depuis `.solo/personas/` ; `fichier` = trouvé sur
   *  le disque du projet (ex. `reports/personas-x.md`), jamais ingéré. */
  origine: "connaissance" | "fichier";
  chemin: string;
  rapport: RapportPersonas;
}

/** Où en est une note entre Solo et `.solo/notes/` (règle à trois voies,
 *  `solo_core::…::notes::etat`). `envoyee` : le disque n'a pas été lu (un
 *  appareil n'en a pas) — Solo ne sait que ce qu'il a envoyé. */
export type EtatNote = "a-jour" | "a-envoyer" | "a-recevoir" | "conflit" | "envoyee";

/** Une note du projet (Documents › Notes). */
export interface NoteProjet {
  code: string;
  titre: string;
  /** Le corps markdown, tel qu'écrit. */
  corps: string;
  /** Le fichier entier, front-matter compris. */
  texte: string;
  maj_le: string;
  etat: EtatNote;
}

export interface RapportNotes {
  envoyees: string[];
  recues: string[];
  conflits: string[];
  a_jour: number;
}

/** Un bloc de connaissance analysé par le parseur de l'ingestion, sans
 *  identité (aperçu de l'éditeur). */
export interface NoeudApercu {
  type_code: string;
  cle: string | null;
  props: Record<string, unknown> | null;
  corps: string;
  enfants: NoeudApercu[];
}

/** Ce que désigne un `[[code]]`. */
export interface CibleMention {
  code: string;
  genre: "note" | "ideation" | "element";
  type_code: string;
  /** Le type du fichier d'où vient l'élément : il décide de l'écran. */
  racine_type: string;
  ideation: string | null;
  titre: string | null;
}

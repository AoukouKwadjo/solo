// Ce que le cœur décide, tel qu'il arrive au client.
//
// Aucun de ces types ne contient de composant : ils portent des **noms de
// cibles** (`intra-composant-nomme`). Le client les relit, le cœur ne sait pas
// ce qu'ils désignent. C'est ce qui rend le client remplaçable — deux clients
// peuvent servir les mêmes noms avec des composants différents.

/** Le moment de présentation (`intra-vue-moment`). */
export type Moment = "coup-d-oeil" | "examen";

/** L'échelle de dégradation (`intra-degradation`). Pas de cinquième cran. */
export type Cran = "plein" | "partiel" | "appel-a-l-action" | "mention";

export type Verdict = "passe" | "previent" | "refuse";

export interface Couts {
  rendu: number;
  attention: number;
}

/** Une vue déclarée, telle que le cœur la rend. */
export interface Vue {
  id: number;
  uid: string;
  sujet_code: string;
  genre: string;
  /** Le nom du composant. C'est **la** clé du registre. */
  cible: string;
  cout_rendu: number;
  cout_attention: number;
  projet_id: number | null;
  capacite_requise: string | null;
  moment_opportun: string | null;
  condition_opportune: string | null;
  sujet_opportun: string | null;
  synthese: boolean;
  /** La cible de la forme brute, quand c'est une synthèse. */
  cible_brut: string | null;
  cran: Cran;
  actif: boolean;
}

/** Un nœud du sous-arbre solution (`intra-graphe-et-ou`). */
export interface Retenu {
  sujet_code: string;
  vue: Vue;
  couts: Couts;
  morceaux: Retenu[];
  morceaux_absents: string[];
  selection: { criteres?: Record<string, string> } | null;
}

/** Un composant, au cran auquel il a pu être montré. */
export interface Montre {
  sujet_code: string;
  cran: Cran;
  /** `null` quand c'est une mention fabriquée depuis le libellé. */
  arbre: Retenu | null;
  libelle: string;
  /** Ce qui a fait descendre d'un cran. Vide si le plein a tenu. */
  parce_que: string;
  charge: number;
}

export interface PageRendue {
  code: string;
  titre: string;
  ordre: number;
  composants: Montre[];
  /** Les invités (`intra-module-invite`) : venus d'un autre module parce qu'un
   *  événement l'exigeait. En appel à l'action — ils ne s'installent pas. */
  invites: Montre[];
  /** L'endroit du reste (`intra-place-du-reste`) : ce qui est au plancher. */
  reste: Montre[];
  charge: number;
  verdict: Verdict;
}

export interface ModuleRendu {
  code: string;
  titre: string;
  /** Nom d'icône Lucide. Opaque au cœur. */
  icone: string;
  /** Quel problème il règle mieux qu'ailleurs (`intra-module-admission`). */
  probleme: string;
  ordre: number;
  pages: PageRendue[];
}

export interface Squelette {
  projet_id: number;
  moment: Moment;
  modules: ModuleRendu[];
  /** Les pages déclarées qui n'ont rien à montrer, donc qui n'existent pas. */
  pages_sans_contenu: string[];
}

/* ── La carte du projet (`intra-carte-du-projet`) ─────────────────────────── */

export type GenreNoeud = "projet" | "module" | "page" | "sujet";
export type LienCarte = "contient" | "vers-le-brut";

export interface NoeudCarte {
  id: string;
  genre: GenreNoeud;
  libelle: string;
  degres: number | null;
  cran: Cran | null;
  orphelin: boolean;
  chemin: string[];
}

export interface AreteCarte {
  de: string;
  vers: string;
  lien: LienCarte;
}

export interface Carte {
  projet_id: number;
  noeuds: NoeudCarte[];
  aretes: AreteCarte[];
  degres_max: number;
  orphelins: string[];
  hors_portee: string[];
}

/* ── Ce que le client sait rendre ─────────────────────────────────────────── */

/**
 * Les capacités **de rendu**, annoncées par le client au cœur.
 *
 * Distinctes de celles de l'agent (`archi-capacites`), qui disent ce que la
 * machine sait faire. Celles-ci disent ce que l'écran sait afficher, et le cœur
 * s'en sert pour écarter les vues qu'on ne saurait pas rendre — sans les
 * masquer : la dégradation prend le relais.
 */
export const CAPACITES_CLIENT: string[] = ["graphe", "svg", "markdown"];

/* ── Évolution de l'organisation (`intra-pattern-organisation`, S73-S74) ──── */

export type GenreMotif =
  | "module-en-tete"
  | "page-jamais-consultee"
  | "composant-toujours-replie";

export type PorteeOrganisation = "projet" | "groupe";

/** Un constat, et la proposition qu'il **autorise**. Il ne déplace rien. */
export interface MotifOrganisation {
  genre: GenreMotif;
  cible: string;
  portee: PorteeOrganisation;
  constat: string;
  autorise: string;
}

/** Une proposition et la décision qui l'a suivie — oui comme non. */
export interface Proposition {
  id: number;
  uid: string;
  projet_id: number;
  genre_motif: string;
  cible: string;
  constat: string;
  autorise: string;
  portee_proposee: PorteeOrganisation;
  sollicitation_id: number | null;
  statut: "proposee" | "acceptee" | "refusee";
  portee_decidee: PorteeOrganisation | null;
  decide_le: string | null;
  /** Ce qui a été fait, en toutes lettres — de quoi le défaire. */
  applique: string;
}

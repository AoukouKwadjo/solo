import {
  Activity,
  AlertTriangle,
  Brain,
  ClipboardList,
  Database,
  FolderKanban,
  GitBranch,
  IdCard,
  Inbox,
  Network,
  Play,
  Settings,
  History,
  Lightbulb,
  ListChecks,
  Scale,
  Settings2,
  Shapes,
  Terminal,
  UserRound,
  Users,
  Workflow,
  type LucideIcon,
  KeyRound,
  FileText,
  NotebookPen,
} from "lucide-react";
import type { EtapeIdee } from "../../stores/windows";

// Les modules graphiques d'un projet ouvert — déclarés **en dur**, ici.
//
// ## Pourquoi en dur, alors que la couche `intrafassage` sait les résoudre
//
// Parce que le développeur veut d'abord une structure d'onglets **arrêtée**,
// pas encore négociée par les contextes. La couche de présentation (S55 → S74)
// n'est ni annulée ni contournée : elle reste entière, testée, et joignable par
// l'onglet « Écran ». Elle reprendra la main quand son socle couvrira ce que
// ces modules montrent.
//
// En attendant, ce fichier est la **seule** source de vérité de la navigation
// basse : un module, sa couleur, son icône, ses onglets. Rien d'autre dans le
// client ne décide de ce qui apparaît.
//
// ## La couleur
//
// Chaque module en porte une. Elle teinte le **châssis** de la fenêtre — barre
// de titre, bande derrière la navigation, bordure — pendant que le contenu
// reste sur une surface opaque. Teinter le contenu lui-même rendrait un tableau
// de commits illisible, et le but de la couleur est de dire *où l'on est*, pas
// de décorer.

export interface OngletModule {
  /** Stable : il entre dans l'identité de la page (historique de la fenêtre). */
  code: string;
  titre: string;
  icone: LucideIcon;
  /** Pour l'idéation seulement : l'étape de la chaîne à rendre. */
  etape?: EtapeIdee;
}

export interface ModuleGraphique {
  code: string;
  titre: string;
  icone: LucideIcon;
  /** Couleur du châssis quand ce module est actif. */
  couleur: string;
  /** Ce qu'il règle mieux qu'ailleurs — l'infobulle, et le critère d'admission. */
  probleme: string;
  onglets: OngletModule[];
}

export const MODULES: ModuleGraphique[] = [
  {
    // En tête, et ouvert par défaut : avant de toucher au dépôt ou à l'idéation,
    // on veut savoir de quel projet il s'agit et le démarrer. Ces trois pages
    // existaient déjà, mais le passage aux modules les avait laissées sans
    // aucune entrée.
    code: "projet",
    titre: "Projet",
    icone: FolderKanban,
    couleur: "#3f6fb5",
    probleme: "savoir ce qu'est ce projet et le démarrer sans chercher où sont ses commandes",
    onglets: [
      { code: "fiche", titre: "Fiche", icone: IdCard },
      // Au téléphone aussi : ses gestes sont proposés à la machine (file).
      { code: "lancement", titre: "Lancement", icone: Play },
      // Le coffre du projet, rangé par accès. Au téléphone : les clés, jamais
      // les valeurs (elles ne quittent pas la machine).
      { code: "identifiants", titre: "Identifiants", icone: KeyRound },
      // Ce que Solo a retenu de ce projet, et ce qu'il lui demande encore.
      // Ces deux pages vivaient dans « Persona » ; elles parlent de Solo et du
      // projet, pas des gens à qui le produit s'adresse.
      { code: "memoire", titre: "Mémoire", icone: Brain },
      { code: "questions", titre: "Questions", icone: ListChecks },
      // Au téléphone, les chemins se tapent : il ne parcourt pas le disque.
      { code: "parametres", titre: "Paramètres", icone: Settings },
    ],
  },
  {
    code: "git",
    titre: "Git",
    icone: GitBranch,
    couleur: "#d9694f",
    probleme: "voir l'état du dépôt et agir dessus sans ouvrir GitLab ni un client git",
    onglets: [
      { code: "etat", titre: "État", icone: Activity },
      { code: "branches", titre: "Branches", icone: GitBranch },
      // Commit, push, pull : lancés sur la machine — proposés depuis le téléphone.
      { code: "outils", titre: "Outils", icone: Terminal },
    ],
  },
  {
    // Les **utilisateurs réels** du produit géré, construits à partir d'une
    // collecte terrain — jamais à partir de ce que l'application sait faire.
    // Ils servent ensuite tels quels, sans retouche, à juger l'existant.
    code: "persona",
    titre: "Persona",
    icone: Users,
    couleur: "#6d5bd0",
    probleme: "savoir pour qui l'on construit, sur preuves, avant de juger ce qui est construit",
    onglets: [
      { code: "personas", titre: "Personas", icone: UserRound },
      { code: "couverture", titre: "Couverture", icone: ClipboardList },
      { code: "analyses", titre: "Analyses", icone: Scale },
    ],
  },
  {
    code: "ideation",
    titre: "Idéation",
    icone: Lightbulb,
    couleur: "#c8912f",
    probleme: "dérouler la chaîne d'idéation sans perdre le fil d'une étape à l'autre",
    onglets: [
      { code: "mindmap", titre: "Mind map", icone: Lightbulb, etape: "mindmap" },
      // Ishikawa puis TRIZ ont lieu **dans** `/solo-howhow`, avant la cascade :
      // ce sont des étapes de raisonnement, pas des pages à lire. Leurs
      // fichiers restent ingérés — le How-How les cite par leurs codes.
      { code: "how-how", titre: "How-How", icone: Lightbulb, etape: "how-how" },
      { code: "sitemap", titre: "Domaines", icone: Lightbulb, etape: "sitemap" },
      { code: "priorites", titre: "Priorités", icone: Scale, etape: "priorites" },
      { code: "taches", titre: "Workflow", icone: ListChecks, etape: "taches" },
      { code: "techno", titre: "Technologie", icone: Settings2, etape: "techno" },
    ],
  },
  {
    // Quatre diagrammes de conception. Chacun lit d'abord le fichier que sa
    // commande a écrit (`.solo/diagramme/<type>/`) ; à défaut, il se dérive de
    // ce que le projet sait déjà — workflows, actions retenues, `db/db.md` —
    // et le dit. Un onglet n'est jamais vide quand la donnée existe ailleurs.
    code: "diagrammes",
    titre: "Diagrammes",
    icone: Shapes,
    couleur: "#2f8fa8",
    probleme: "voir la conception d'ensemble sans la redessiner à la main à chaque changement",
    onglets: [
      { code: "cas-utilisation", titre: "Cas d'utilisation", icone: Users },
      { code: "mct", titre: "MCT", icone: Network },
      { code: "sequence", titre: "Séquence", icone: Workflow },
      { code: "mcd", titre: "MCD", icone: Database },
    ],
  },
  {
    // Ce qu'on écrit soi-même sur le projet. Une note vit dans Solo **et** dans
    // `.solo/notes/` : l'IA du projet la lit et peut y répondre, même quand
    // Solo n'est pas ouvert. On peut en écrire au téléphone ; l'échange avec le
    // projet, lui, se fait sur la machine.
    code: "documents",
    titre: "Documents",
    icone: FileText,
    couleur: "#8a6a4f",
    probleme: "noter ce qu'on sait du projet là où son IA le lira, sans quitter Solo",
    onglets: [
      { code: "notes", titre: "Notes", icone: NotebookPen },
    ],
  },
  {
    code: "historique",
    titre: "Historique",
    icone: History,
    couleur: "#3d8f7d",
    probleme: "savoir ce qui s'est passé sur ce projet sans relire tout le journal",
    onglets: [
      // En tête : ce qui attend une décision passe avant ce qui est fait. Les
      // gestes faits depuis un téléphone, à confirmer devant la machine.
      { code: "file", titre: "File d'attente", icone: Inbox },
      { code: "commits", titre: "Commits", icone: History },
      { code: "decisions", titre: "Décisions", icone: Scale },
      { code: "anomalies", titre: "Anomalies", icone: AlertTriangle },
    ],
  },
];

/** Ce qu'ouvre un projet quand on l'ouvre sans préciser où : la tuile, « Voir »,
 *  la fin du wizard. Un seul endroit, pour que les trois ne divergent pas. */
export const OUVERTURE_PROJET = { module: "projet", onglet: "fiche" } as const;

/** Le module portant ce code, ou le premier. Jamais `undefined` : la fenêtre
 *  doit toujours pouvoir se rendre, même sur un code devenu obsolète. */
export function moduleDe(code: string | null | undefined): ModuleGraphique {
  return MODULES.find((m) => m.code === code) ?? MODULES[0];
}

/** L'onglet portant ce code dans ce module, ou le premier du module. */
export function ongletDe(m: ModuleGraphique, code: string | null | undefined): OngletModule {
  return m.onglets.find((o) => o.code === code) ?? m.onglets[0];
}

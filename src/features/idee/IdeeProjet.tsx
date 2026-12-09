import { useEffect, useMemo, useState } from "react";
import { Button, Select, TooltipRiche } from "../../components/ui";
import {
  AlertTriangle,
  Check,
  Lightbulb,
  RefreshCw,
  Sparkles,
} from "lucide-react";

import { PageDiagramme, type DetailNoeud } from "../../components/PageDiagramme";
import type { DetailDiagramme } from "../../components/detail-diagramme";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import { useIdeationStore } from "../../stores/ideation";
import type { EtapeIdee } from "../../stores/windows";
import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import type { NoeudConnaissance } from "../connaissance/RenduElement";
import { RenduElement } from "../connaissance/RenduElement";
import {
  ModalIdeation,
  type GroupeChoix,
  type ResumeIdeation,
} from "./composants/ModalIdeation";
import { useCompact } from "../../lib/mode-client";
import { libelleChoix } from "../../components/ChoixFeuille";
import { BadgeIdeation } from "./composants/BadgeIdeation";
import {
  MindMap,
  type LienImplique,
  type MindMapData,
  type Noeud as MindNoeud,
} from "./composants/MindMap";
import { titreEtape } from "../windows/pages-idee";
import { avisParCible, constatsDe } from "../personas/avis";
import { AvisPersonas, BilanAvis } from "../personas/AvisPersonas";
import { useRevision } from "../../stores/connaissance";
import { usePageActive } from "../windows/page-active";

interface Props {
  projetId: number;
  etape: EtapeIdee;
}

// `type_code` des éléments d'une étape : `idee-<etape>` (cf. module-ideation.md).
function prefixeEtape(etape: EtapeIdee): string {
  return `idee-${etape}`;
}

/** Nom d'idéation porté par une racine de diagramme (front-matter `ideation:`).
 *  `""` = fichier sans idéation (ancien format) → bucket « (sans idéation) ». */
function ideationDe(n: NoeudConnaissance): string {
  const v = n.props?.ideation;
  return typeof v === "string" ? v : "";
}

/** Date d'idéation d'une racine (front-matter `date:`), `""` si absente. */
function dateIdeationDe(n: NoeudConnaissance): string {
  const v = n.props?.date;
  return typeof v === "string" ? v : "";
}

function titreDiagramme(cle: string | null): string {
  if (!cle) return "—";
  return cle.charAt(0).toUpperCase() + cle.slice(1).replace(/[-_]/g, " ");
}

/** La prose qui précède la PREMIÈRE vue : c'est elle qui décrit la page.
 *  Après, un `::: titre` annonce la vue suivante et appartient à l'onglet, pas
 *  à la description. */
function introAvantVues(enfants: NoeudConnaissance[]): NoeudConnaissance[] {
  const premiere = enfants.findIndex(
    (e) => DIAGRAMMES.includes(e.type_code) && e.type_code !== "mindmap",
  );
  const avant = premiere === -1 ? enfants : enfants.slice(0, premiere);
  // Le dernier `titre` juste avant une vue la nomme : il n'est pas descriptif.
  const utiles =
    premiere === -1
      ? avant
      : avant.filter(
          (e, i) => !(e.type_code === "titre" && i === avant.length - 1),
        );
  return utiles.filter((e) => INTRO.includes(e.type_code));
}

/** Description de la page, assemblée depuis les blocs de prose (`titre`,
 *  `analyse`…) : le `titre` devient un titre markdown, le reste suit. */
function texteIntro(blocs: NoeudConnaissance[]): string {
  return blocs
    .map((b) => {
      const corps = b.corps || "";
      if (b.type_code === "titre") {
        const t = (b.props?.titre as string) || corps.trim();
        return t ? `## ${t}` : "";
      }
      return corps;
    })
    .filter(Boolean)
    .join("\n\n");
}

const LIBELLE_TYPE_VUE: Record<string, string> = {
  diagramme: "Diagramme",
  flux: "Flux",
  swimlane: "Workflow",
  tableau: "Tableau",
  arbre: "Arbre",
  arborescence: "Arborescence",
  fishbone: "Ishikawa",
  technos: "Technologies",
};

/** Découpe les enfants d'un diagramme en **vues nommées**.
 *
 *  Le nom vient du `titre` que Claude a écrit, dans cet ordre de préséance :
 *  la prop `titre` du bloc, sinon le **dernier bloc `::: titre` qui le
 *  précède** — c'est la forme réellement employée dans `.solo/idee/techno/`
 *  (un `::: titre` annonce le `::: diagramme` ou `::: tableau` qui suit).
 *  Sans rien de tout ça, le type sert de repli. Deux `tableau` d'affilée ne
 *  doivent jamais s'appeler tous les deux « Tableau ». */
function vuesNommees(
  enfants: NoeudConnaissance[],
): { bloc: NoeudConnaissance; libelle: string }[] {
  const out: { bloc: NoeudConnaissance; libelle: string }[] = [];
  let dernierTitre = "";
  enfants.forEach((e, i) => {
    if (e.type_code === "titre") {
      dernierTitre = (e.props?.titre as string) || (e.corps || "").trim();
      return;
    }
    if (!DIAGRAMMES.includes(e.type_code) || e.type_code === "mindmap") return;
    const propre =
      (e.props?.titre as string) ||
      (e.props?.nom as string) ||
      (e.props?.label as string) ||
      "";
    const libelle =
      propre ||
      dernierTitre ||
      LIBELLE_TYPE_VUE[e.type_code] ||
      `Vue ${i + 1}`;
    dernierTitre = ""; // un titre nomme UNE vue, pas toutes les suivantes
    out.push({ bloc: e, libelle });
  });
  return out;
}

// ── Helpers dérivation (partagés par Domaines / Priorités / Workflow) ────────

/** Aplatit l'arbre de connaissance (les blocs `principe`/`action`/`relations`
 *  sont des enfants des racines `idee-*`, pas des racines). */
function aplatir(arbre: NoeudConnaissance[]): NoeudConnaissance[] {
  const out: NoeudConnaissance[] = [];
  const rec = (n: NoeudConnaissance) => {
    out.push(n);
    n.enfants.forEach(rec);
  };
  arbre.forEach(rec);
  return out;
}

/** Libellé lisible d'un nœud : `titre` canonique, mais on tolère `nom`/`label`
 *  (synonymes que Claude emploie parfois) avant de retomber sur `cle`/`code`. */
function libelleNoeud(n: NoeudConnaissance, code = ""): string {
  return (
    (n.props?.titre as string) ||
    (n.props?.nom as string) ||
    (n.props?.label as string) ||
    n.cle ||
    code
  );
}

/** Actions How-How retenues (blocs `action` avec `retenu: true`). */
function actionsRetenues(
  tous: NoeudConnaissance[],
): { code: string; nom: string }[] {
  return tous
    .filter(
      (n) =>
        n.type_code === "action" &&
        (n.props?.retenu === true || n.props?.retenu === "true"),
    )
    .map((n) => ({
      code: (n.props?.code as string) ?? n.cle ?? "",
      nom: libelleNoeud(n),
    }))
    .filter((a) => a.code);
}

// Un diagramme peut être rendu par différents blocs selon l'étape ; on regroupe
// l'intro (prose) et les vues graphiques comme le fait la page Test.
const INTRO = ["titre", "analyse", "narratif", "note"];
// Types réellement rendus par RenduElement pour la phase Idée.
const DIAGRAMMES = [
  "diagramme",
  "flux",
  "swimlane",
  "tableau",
  "arbre",
  "arborescence",
  "fishbone",
  "technos",
  "mindmap",
];

/** Fenêtre Idée d'un projet : une étape de la chaîne d'idéation à la fois
 *  (onglets dans le title bar). Chaque étape peut contenir PLUSIEURS diagrammes
 *  (ishikawa/`<probleme>`, triz/`<cause>`, how-how/`<principe>` sont des
 *  collections) → un select choisit lequel afficher, comme la page Test.
 *  Solo n'affiche que ce que Claude a écrit dans `.solo/idee/`. */
export function IdeeProjet({ projetId, etape }: Props) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const compact = useCompact();
  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [choix, setChoix] = useState<string>("");
  // Thème sélectionné dans l'onglet Workflow (collection `idee-workflow`).
  const [workflowChoix, setWorkflowChoix] = useState<string>("");
  // Thème racine sélectionné dans l'onglet Priorités (`""` = tous).
  const [prioriteChoix, setPrioriteChoix] = useState<string>("");
  const [sync, setSync] = useState(false);
  // Détail affiché pour la vue courante — UN SEUL état de sélection pour les
  // 3 vues (mindmap, sitemap, matrice), converti en
  // `DetailNoeud` générique : c'est `PageDiagramme` qui décide où et comment
  // le montrer (sidebar gauche non-modale), pas chaque vue individuellement.
  const [detail, setDetail] = useState<DetailNoeud | null>(null);
  // Onglet actif parmi les visualisations d'un même diagramme (ex. Technologie
  // : diagramme / technos / tableau) — `""` = la première.
  const [vueChoix, setVueChoix] = useState<string>("");

  // Idéation courante (partagée entre les onglets via le store — chaque onglet
  // est une instance séparée d'IdeeProjet).
  const ideationCourante = useIdeationStore((s) => s.courante[projetId] ?? "");
  const choisirIdeation = useIdeationStore((s) => s.choisirIdeation);

  const revision = useRevision(projetId);
  const pageActive = usePageActive();
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  // Idéations présentes dans le projet : dérivées du front-matter `ideation:` des
  // racines `idee-*`. Une idéation = { nom, date la plus récente, nb d'éléments }.
  const ideations = useMemo<ResumeIdeation[]>(() => {
    const racines = construireArbre(elements).filter((n) =>
      n.type_code.startsWith("idee-"),
    );
    const parNom = new Map<string, { dates: Set<string>; n: number }>();
    for (const r of racines) {
      const nom = ideationDe(r);
      if (!nom) continue; // fichiers sans idéation : hors liste (bucket implicite)
      const e = parNom.get(nom) ?? { dates: new Set<string>(), n: 0 };
      const d = dateIdeationDe(r);
      if (d) e.dates.add(d);
      e.n += 1;
      parNom.set(nom, e);
    }
    return [...parNom.entries()]
      .map(([nom, e]) => {
        const triees = [...e.dates].sort();
        return {
          nom,
          date: triees.length ? triees[triees.length - 1] : "",
          elements: e.n,
        };
      })
      .sort((a, b) => b.date.localeCompare(a.date)); // plus récente d'abord
  }, [elements]);

  // Présélection : la plus récente si aucune idéation choisie et qu'il en existe.
  // « Rien choisi » (absent du store) n'est pas « toutes » (`""`, choisi dans la
  // modal) : sans cette distinction, choisir « toutes » était aussitôt annulé.
  const dejaChoisie = useIdeationStore((s) => projetId in s.courante);
  useEffect(() => {
    if (!dejaChoisie && ideations.length > 0) {
      choisirIdeation(projetId, ideations[0].nom);
    }
  }, [ideations, dejaChoisie, projetId, choisirIdeation]);

  // Changer d'idéation → réinitialiser la sélection de diagramme (sinon un `cle`
  // périmé provoquerait un fallback silencieux sur le premier diagramme) ET le
  // détail affiché (sinon le panneau resterait ouvert sur un nœud d'une autre
  // idéation).
  useEffect(() => {
    setChoix("");
    setWorkflowChoix("");
    setPrioriteChoix("");
    setDetail(null);
    setVueChoix("");
  }, [ideationCourante]);

  /** Une racine appartient-elle à l'idéation courante ? (`""` = pas de filtre). */
  const appartientIdeation = (n: NoeudConnaissance): boolean =>
    ideationCourante === "" || ideationDe(n) === ideationCourante;

  // Diagrammes de l'étape = racines `idee-<etape>` (chaque `cle` = un diagramme),
  // filtrées par l'idéation courante.
  const prefixe = prefixeEtape(etape);
  const diagrammes = useMemo(
    () =>
      construireArbre(elements)
        .filter((n) => n.type_code.startsWith(prefixe))
        .filter(appartientIdeation)
        .sort((a, b) => (a.cle ?? "").localeCompare(b.cle ?? "")),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [elements, prefixe, ideationCourante],
  );

  const courant = useMemo(
    () => diagrammes.find((d) => d.cle === choix) ?? diagrammes[0],
    [diagrammes, choix],
  );

  const enfants = courant?.enfants ?? [];
  // La description, c'est la prose AVANT la première vue. Au-delà, un `titre`
  // ne décrit plus la page : il nomme la vue qui le suit (cf. `vuesNommees`).
  const intro = introAvantVues(enfants);
  // Le mindmap a son propre rendu (liens transverses) → sorti des vues génériques.
  const vues = vuesNommees(enfants);

  // Bloc mindmap du diagramme courant : données + liens « implique » (props.relations).
  const mindmap = useMemo(() => {
    if (etape !== "mindmap") return null;
    const bloc = enfants.find((e) =>
      ["mindmap", "carte-mentale"].includes(e.type_code),
    );
    if (!bloc) return null;
    const data = bloc.props as unknown as MindMapData;
    // Garde-fou : sans `branches` (bloc mal formé), on ne rend rien plutôt que crasher.
    if (!Array.isArray(data?.branches)) return null;
    const brut = Array.isArray((bloc.props as { relations?: unknown }).relations)
      ? ((bloc.props as { relations: unknown[] }).relations as Record<string, unknown>[])
      : [];
    const liens: LienImplique[] = brut
      .filter((l) => typeof l.de === "string" && typeof l.vers === "string")
      .map((l) => ({ de: String(l.de), vers: String(l.vers) }));
    return { data, liens };
  }, [etape, enfants]);

  // L'arbre de l'idéation courante (filtré au niveau racine, avant `aplatir`) :
  // Domaines et Priorités y croisent thèmes et actions retenues.
  const arbre = useMemo(
    () => construireArbre(elements).filter(appartientIdeation),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [elements, ideationCourante],
  );
  // Étape « Domaines » : découpage DÉCIDÉ par Claude (DDD / bounded contexts,
  // MECE) dans `.solo/idee/domaines.md` — des blocs `::: theme { code, titre,
  // parent?, taches?: [hh-…] }`. Solo ne regroupe PAS : il reconstruit l'arbre
  // (thèmes → sous-thèmes via `parent`), le représente en WBS, et vérifie MECE.
  // Les tâches ne vivent que sur les FEUILLES et ne s'affichent qu'au clic.
  const domaines = useMemo<DonneesDomaines | null>(() => {
    if (etape !== "sitemap") return null;
    const tous = aplatir(arbre);
    const retenues = actionsRetenues(tous); // { code, nom }
    const nomParCode = new Map(retenues.map((a) => [a.code, a.nom]));

    const blocs = tous.filter((n) => n.type_code === "theme");
    if (blocs.length === 0) return null;

    // Construit les nœuds (à plat) indexés par code.
    const parCode = new Map<string, NoeudTheme>();
    const parentDe = new Map<string, string | null>();
    for (const b of blocs) {
      const code = (b.props?.code as string) ?? b.cle ?? "";
      if (!code) continue;
      const codesTaches = Array.isArray(b.props?.taches)
        ? (b.props.taches as unknown[]).map((c) => String(c))
        : [];
      parCode.set(code, {
        code,
        nom: libelleNoeud(b, code),
        description: b.corps || (b.props?.description as string) || "",
        enfants: [],
        taches: codesTaches.map((c) => ({ code: c, nom: nomParCode.get(c) ?? c })),
      });
      parentDe.set(code, (b.props?.parent as string) ?? null);
    }

    // Rattache enfants→parents ; les racines = parent null/introuvable/cyclique.
    const parentsInvalides: string[] = [];
    const racines: NoeudTheme[] = [];
    const estAncetre = (a: string, b: string): boolean => {
      // a est-il un ancêtre de b ? (détection de cycle avant rattachement)
      let cur = parentDe.get(a) ?? null;
      const vus = new Set<string>();
      while (cur) {
        if (cur === b) return true;
        if (vus.has(cur)) break;
        vus.add(cur);
        cur = parentDe.get(cur) ?? null;
      }
      return false;
    };
    for (const [code, noeud] of parCode) {
      const parent = parentDe.get(code) ?? null;
      if (parent == null) {
        racines.push(noeud);
      } else if (!parCode.has(parent) || estAncetre(parent, code)) {
        parentsInvalides.push(code);
        racines.push(noeud); // rendu quand même, à la racine
      } else {
        parCode.get(parent)!.enfants.push(noeud);
      }
    }

    // Contrôles MECE (sur les FEUILLES uniquement).
    const compteParCode = new Map<string, number>();
    const inconnues = new Set<string>();
    const rattachees = new Set<string>();
    const tachesHorsFeuille: string[] = [];
    for (const noeud of parCode.values()) {
      const estFeuille = noeud.enfants.length === 0;
      if (noeud.taches.length > 0 && !estFeuille) {
        tachesHorsFeuille.push(noeud.nom);
      }
      if (!estFeuille) continue;
      for (const t of noeud.taches) {
        compteParCode.set(t.code, (compteParCode.get(t.code) ?? 0) + 1);
        if (nomParCode.has(t.code)) rattachees.add(t.code);
        else inconnues.add(t.code);
      }
    }

    const mece: ControleMece = {
      multiples: [...compteParCode.entries()]
        .filter(([, n]) => n > 1)
        .map(([code]) => code),
      orphelines: retenues
        .filter((a) => !rattachees.has(a.code))
        .map((a) => a.nom),
      inconnues: [...inconnues],
      tachesHorsFeuille,
      parentsInvalides,
    };

    return { racines, mece };
  }, [etape, arbre]);

  // Étape « Priorités » : matrice Impact × Effort au niveau des TÂCHES. Un point =
  // une action retenue portant `impact`/`effort` (décidés par Claude sur le bloc
  // `::: action`). Le select filtre par THÈME (via `domaines.md`) : thème feuille
  // → ses tâches ; thème parent → toutes les tâches de ses sous-thèmes.
  const priorites = useMemo(() => {
    if (etape !== "priorites") return null;
    const tous = aplatir(arbre);
    const retenues = actionsRetenues(tous);
    if (retenues.length === 0) return null;

    // Arbre des thèmes (domaines.md) : parent + nom + tâches par feuille.
    const themes = tous.filter((n) => n.type_code === "theme");
    const parentDe = new Map<string, string | null>();
    const nomDe = new Map<string, string>();
    const tachesDe = new Map<string, string[]>();
    for (const n of themes) {
      const code = (n.props?.code as string) ?? n.cle ?? "";
      if (!code) continue;
      parentDe.set(code, (n.props?.parent as string) ?? null);
      nomDe.set(code, libelleNoeud(n, code));
      tachesDe.set(
        code,
        Array.isArray(n.props?.taches)
          ? (n.props.taches as unknown[]).map((c) => String(c))
          : [],
      );
    }
    const racineDe = (code: string): string => {
      let cur = code;
      const vus = new Set<string>();
      while (true) {
        const p = parentDe.get(cur);
        if (p == null || !parentDe.has(p) || vus.has(p)) return cur;
        vus.add(cur);
        cur = p;
      }
    };

    // tâche → thème racine (via la feuille qui la porte).
    const racineParTache = new Map<string, string>();
    for (const [themeCode, codes] of tachesDe) {
      const racine = racineDe(themeCode);
      for (const t of codes) racineParTache.set(t, racine);
    }

    // Thèmes racines présents (pour le select de filtre).
    const racines = themes
      .map((n) => (n.props?.code as string) ?? n.cle ?? "")
      .filter((code) => code && (parentDe.get(code) ?? null) == null)
      .map((code) => ({ code, nom: nomDe.get(code) ?? code }));

    const points: PointMatrice[] = tous
      .filter(
        (n) =>
          n.type_code === "action" &&
          (n.props?.retenu === true || n.props?.retenu === "true") &&
          n.props?.impact != null &&
          n.props?.effort != null,
      )
      .map((n) => {
        const code = (n.props?.code as string) ?? n.cle ?? "";
        const racineCode = racineParTache.get(code);
        return {
          code,
          nom: libelleNoeud(n, code),
          impact: Number(n.props?.impact) || 0,
          effort: Number(n.props?.effort) || 0,
          priorite:
            n.props?.priorite != null ? Number(n.props.priorite) : undefined,
          description: n.corps || (n.props?.description as string) || "",
          dependDe: [],
          requisePar: [],
          racineCode,
          theme: racineCode ? nomDe.get(racineCode) : undefined,
        };
      })
      .filter((p) => p.nom);

    return { points, racines };
  }, [etape, arbre]);

  // Points affichés = filtrés par le thème racine choisi (`""` = tous).
  const matrice = useMemo<PointMatrice[] | null>(() => {
    if (!priorites) return null;
    const pts = prioriteChoix
      ? priorites.points.filter((p) => p.racineCode === prioriteChoix)
      : priorites.points;
    return pts.length > 0 ? pts : null;
  }, [priorites, prioriteChoix]);

  // Onglet « Workflow » : swimlanes d'EXÉCUTION, un fichier par thème (collection
  // `idee/workflow/<theme>.md` → type `idee-workflow`). Un select (en-tête)
  // choisit le thème.
  const workflows = useMemo(
    () =>
      construireArbre(elements)
        .filter((n) => n.type_code === "idee-workflow")
        .filter(appartientIdeation)
        .sort((a, b) => (a.cle ?? "").localeCompare(b.cle ?? "")),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [elements, ideationCourante],
  );
  const workflowCourant = useMemo(
    () => workflows.find((w) => w.cle === workflowChoix) ?? workflows[0],
    [workflows, workflowChoix],
  );
  // Même découpage que pour un diagramme d'étape : la prose (`titre`/`analyse`)
  // va dans la DESCRIPTION de la page, jamais dans la carte du diagramme.
  const workflowEnfants = workflowCourant?.enfants ?? [];
  const workflowIntro = introAvantVues(workflowEnfants);
  const workflowVues = vuesNommees(workflowEnfants);

  const synchroniser = () => {
    setSync(true);
    // Ingère la catégorie `idee/` puis résout les relations transverses, comme
    // le fait l'ingestion projet complète.
    connaissanceApi
      .ingererCategorie(projetId, "idee")
      .then((n) => {
        notifier(`${n} fichier(s) d'idéation synchronisé(s).`, "succes");
        return connaissanceApi.resoudreRelations(projetId);
      })
      .then(() => connaissanceApi.lister(projetId))
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setSync(false));
  };

  // Titre + filtres/sélecteurs + bouton sync : UNE seule ligne, dans l'en-tête
  // de la section Description elle-même (`PageDiagramme.titre`/`actions`) —
  // il n'y a plus de bandeau séparé au-dessus.
  // DÉBUT du header : l'identité de la page — titre, puis badge d'idéation.
  const titreEntete = (
    <span className="flex items-center gap-2">
      <Lightbulb className="h-5 w-5 shrink-0 text-amber-500" />
      <span className="truncate">{titreEtape(etape)}</span>
    </span>
  );

  // Le badge dit DE QUOI parle la page : il appartient à l'identité, pas aux
  // filtres — il ne restreint pas ce qui est montré, il dit quel corpus on lit.
  // Avis des personas (`/solo-ideation-personas`) : lus dans les audits, jamais
  // recopiés dans l'idéation — retrouvés par le `code` qu'ils visent.
  const constats = useMemo(() => constatsDe(elements), [elements]);
  const avis = useMemo(
    () => avisParCible(constats, ideationCourante),
    [constats, ideationCourante],
  );
  const etapeJugee = etape === "priorites" ? "how-how" : etape;
  const avisEtape = constats.filter(
    (c) =>
      c.axe === "ideation" &&
      c.etape === etapeJugee &&
      (!ideationCourante || !c.ideation || c.ideation === ideationCourante),
  );
  const detailAffiche = useMemo<DetailNoeud | null>(() => {
    if (!detail) return null;
    const cles = [detail.id, typeof detail.titre === "string" ? detail.titre : undefined];
    const trouves = cles.flatMap((k) => (k ? (avis.get(k) ?? []) : []));
    if (trouves.length === 0) return detail;
    return {
      ...detail,
      contenu: (
        <>
          {detail.contenu}
          <AvisPersonas avis={[...new Set(trouves)]} />
        </>
      ),
    };
  }, [detail, avis]);

  // Un bloc de diagramme (swimlane, treemap…) a été cliqué : son détail entre
  // dans le MÊME panneau que les autres vues de la page.
  const detailDepuisBloc = (d: DetailDiagramme | null) =>
    setDetail(
      d && {
        id: d.id,
        titre: d.titre,
        sousTitre: d.sousTitre,
        contenu: d.contenu,
      },
    );

  // Les mêmes choix, pour le client mobile : rangés en arbre dans la modale
  // des idéations, sous l'idéation courante, au lieu de déborder de l'en-tête.
  const choixEtape: GroupeChoix[] = [];
  if (diagrammes.length > 0)
    choixEtape.push({
      titre: "Diagramme",
      courant: courant?.cle ?? "",
      options: diagrammes.map((d) => ({ valeur: d.cle ?? "", libelle: titreDiagramme(d.cle) })),
      choisir: (v) => {
        setChoix(v);
        setDetail(null);
        setVueChoix("");
      },
    });
  if (etape === "taches" && workflows.length > 0)
    choixEtape.push({
      titre: "Thème du workflow",
      courant: workflowCourant?.cle ?? "",
      options: workflows.map((w) => ({ valeur: w.cle ?? "", libelle: titreDiagramme(w.cle) })),
      choisir: setWorkflowChoix,
    });
  if (etape === "priorites" && (priorites?.racines.length ?? 0) > 0)
    choixEtape.push({
      titre: "Thème",
      courant: prioriteChoix,
      options: [
        { valeur: "", libelle: "Tous les thèmes" },
        ...priorites!.racines.map((r) => ({ valeur: r.code, libelle: r.nom })),
      ],
      choisir: (v) => {
        setPrioriteChoix(v);
        setDetail(null);
      },
    });

  const badges = (
    <span className="flex min-w-0 items-center gap-2">
      <BadgeIdeation
        projetId={projetId}
        sousChoix={compact ? libelleChoix(choixEtape) : null}
      />
      <BilanAvis avis={avisEtape} />
    </span>
  );

  // MILIEU du header : les filtres. Un `<select>` ne sait pas revenir à la
  // ligne — au lieu de le laisser s'étirer et couper son texte, on lui donne
  // une largeur bornée qui s'adapte à son contenu (`w-auto max-w-56`).
  // Bureau seulement : le mobile les trouve dans la modale (`choixEtape`).
  const filtres = compact ? null : (
    <div className="flex flex-nowrap items-center gap-2">
      {diagrammes.length > 0 && (
        <Select
          className="w-auto max-w-56"
          sizing="sm"
          value={courant?.cle ?? ""}
          onChange={(e) => {
            setChoix(e.target.value);
            setDetail(null);
            setVueChoix("");
          }}
        >
          {diagrammes.map((d) => (
            <option key={d.id} value={d.cle ?? ""}>
              {titreDiagramme(d.cle)}
            </option>
          ))}
        </Select>
      )}
      {/* Workflow : select du thème (collection idee-workflow). */}
      {etape === "taches" && workflows.length > 0 && (
        <Select
          className="w-auto max-w-56"
          sizing="sm"
          value={workflowCourant?.cle ?? ""}
          onChange={(e) => setWorkflowChoix(e.target.value)}
        >
          {workflows.map((w) => (
            <option key={w.id} value={w.cle ?? ""}>
              {titreDiagramme(w.cle)}
            </option>
          ))}
        </Select>
      )}
      {/* Priorités : filtre par thème racine du WBS. */}
      {etape === "priorites" && (priorites?.racines.length ?? 0) > 0 && (
        <Select
          className="w-auto max-w-56"
          sizing="sm"
          value={prioriteChoix}
          onChange={(e) => {
            setPrioriteChoix(e.target.value);
            setDetail(null);
          }}
        >
          <option value="">Tous les thèmes</option>
          {priorites!.racines.map((r) => (
            <option key={r.code} value={r.code}>
              {r.nom}
            </option>
          ))}
        </Select>
      )}
    </div>
  );

  // FIN du header : les actions.
  const ctaEntete = (
    // Aussi depuis le téléphone : l'agent relit `.solo/` sur la machine. Hors
    // connexion, un message passager le dit (`HorsConnexion`).
    <Button color="light" size="sm" onClick={synchroniser} disabled={sync}>
      <RefreshCw className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
      Synchroniser
    </Button>
  );

  return (
    <div className="h-full min-h-0">
      {etape === "sitemap" ? (
        <PageDiagramme
          titre={titreEntete}
          badges={badges}
          filtres={filtres}
          actions={ctaEntete}
          description="WBS des thèmes métier (DDD/MECE), décidé par Claude. Clique un thème ou sous-thème pour sa description et ses tâches."
          detail={detailAffiche}
          onFermerDetail={() => setDetail(null)}
        >
          <VueSitemap
            donnees={domaines}
            selCode={detail?.id ?? null}
            onSelectionner={(t) =>
              setDetail(detailDeTheme(t, tachesAgregees(t)))
            }
          />
        </PageDiagramme>
      ) : etape === "priorites" ? (
        <PageDiagramme
          titre={titreEntete}
          badges={badges}
          filtres={filtres}
          actions={ctaEntete}
          description="Matrice Impact × Effort des tâches retenues — les quick wins (haut-gauche) d'abord. Impact et effort sont décidés par Claude, Solo se contente de placer."
          detail={detailAffiche}
          onFermerDetail={() => setDetail(null)}
        >
          <VueMatrice
            points={matrice}
            selCode={detail?.id ?? null}
            onSelectionner={(p) => setDetail(detailDePoint(p))}
          />
        </PageDiagramme>
      ) : etape === "taches" ? (
        <PageDiagramme
          titre={titreEntete}
          badges={badges}
          filtres={filtres}
          actions={ctaEntete}
          description={
            workflowIntro.length > 0
              ? texteIntro(workflowIntro)
              : "Workflow d'exécution du thème sélectionné (swimlane), choisi dans l'en-tête."
          }
          vues={
            workflowVues.length > 0
              ? workflowVues.map((v, i) => ({
                  code: String(v.bloc.id ?? i),
                  libelle: v.libelle,
                  contenu: <RenduElement noeud={v.bloc} />,
                }))
              : undefined
          }
          vueActive={vueChoix}
          onChangerVue={setVueChoix}
          detail={detailAffiche}
          onFermerDetail={() => setDetail(null)}
          onDetailBloc={detailDepuisBloc}
        >
          {workflowVues.length === 0 && (
            <p className="py-8 text-center text-sm text-muted">
              Aucun workflow. Demande à Claude un swimlane d'exécution par thème
              dans{" "}
              <code className="rounded bg-fg/10 px-1">.solo/idee/workflow/&lt;theme&gt;.md</code>
              {" "}(<code className="rounded bg-fg/10 px-1">/solo-workflow</code>),
              puis « Synchroniser ».
            </p>
          )}
        </PageDiagramme>
      ) : !courant ? (
        <PageDiagramme
          titre={titreEntete}
          badges={badges}
          filtres={filtres}
          actions={ctaEntete}
          description="Aucun diagramme pour cette étape."
          detail={null}
          onFermerDetail={() => {}}
        >
          <div className="flex flex-col items-center justify-center gap-2 py-12 text-center">
            <Lightbulb className="h-10 w-10 text-muted/50" />
            <p className="text-sm font-medium text-fg">
              Aucun diagramme pour « {titreEtape(etape)} »
            </p>
            <p className="text-xs text-muted">
              Demande à Claude Code d'explorer cette idée : il écrira{" "}
              <code className="rounded bg-fg/10 px-1">.solo/idee/</code> puis
              « Synchroniser ».
            </p>
          </div>
        </PageDiagramme>
      ) : mindmap ? (
        <PageDiagramme
          titre={titreEntete}
          badges={badges}
          filtres={filtres}
          actions={ctaEntete}
          description={
            intro.length > 0
              ? texteIntro(intro)
              : "Ce diagramme n'a pas encore de descriptif."
          }
          detail={detailAffiche}
          onFermerDetail={() => setDetail(null)}
        >
          <MindMap
            data={mindmap.data}
            liens={mindmap.liens}
            onSelect={(n) => setDetail(n ? detailDeMindNoeud(n) : null)}
            selection={detail?.id ?? null}
          />
        </PageDiagramme>
      ) : (
        <PageDiagramme
          titre={titreEntete}
          badges={badges}
          filtres={filtres}
          actions={ctaEntete}
          description={
            intro.length > 0
              ? texteIntro(intro)
              : "Ce diagramme n'a pas encore de descriptif."
          }
          // Plusieurs blocs de vue (ex. Technologie : diagramme + technos +
          // tableau) → tabs DANS la carte, pas des sections empilées.
          vues={
            vues.length > 0
              ? vues.map((v, i) => ({
                  code: String(v.bloc.id ?? i),
                  libelle: v.libelle,
                  contenu: <RenduElement noeud={v.bloc} />,
                }))
              : undefined
          }
          vueActive={vueChoix}
          onChangerVue={setVueChoix}
          detail={detailAffiche}
          onFermerDetail={() => setDetail(null)}
          onDetailBloc={detailDepuisBloc}
        >
          {vues.length === 0 && (
            <p className="text-sm text-muted italic">
              Ce diagramme n'a pas encore de vue graphique.
            </p>
          )}
        </PageDiagramme>
      )}

      {/* Une seule modale : celle de la page visible (les autres restent montées). */}
      {pageActive && <ModalIdeation projetId={projetId} ideations={ideations} choix={choixEtape} />}
    </div>
  );
}

/** Un nœud de l'arbre WBS des thèmes : thème ou sous-thème. Ne contient JAMAIS de
 *  tâche comme enfant d'arbre — les tâches vivent dans `taches` (feuilles) et ne
 *  s'affichent qu'au clic. */
interface NoeudTheme {
  code: string;
  nom: string;
  /** Description markdown (corps du bloc `::: theme`). */
  description: string;
  /** Sous-thèmes (récursif). */
  enfants: NoeudTheme[];
  /** Tâches rangées ici (uniquement sur une feuille : `enfants` vide). */
  taches: { code: string; nom: string }[];
}

/** Contrôles MECE (déterministes) sur le découpage en thèmes : Solo ne juge pas le
 *  découpage, il vérifie l'exclusivité (une tâche dans ≤ 1 feuille), l'exhaustivité
 *  (toute tâche retenue rangée), et signale les incohérences de structure. */
interface ControleMece {
  /** Codes de tâches listés dans ≥ 2 feuilles (violent l'exclusivité). */
  multiples: string[];
  /** Libellés des tâches retenues rangées dans aucune feuille (exhaustivité). */
  orphelines: string[];
  /** Codes de tâches listés mais introuvables parmi les actions retenues. */
  inconnues: string[];
  /** Thèmes qui portent des tâches ALORS qu'ils ont des sous-thèmes (interdit). */
  tachesHorsFeuille: string[];
  /** `parent` référencé mais introuvable, ou cycle détecté. */
  parentsInvalides: string[];
}

interface DonneesDomaines {
  racines: NoeudTheme[];
  mece: ControleMece;
}

interface PointMatrice {
  code: string;
  nom: string;
  impact: number;
  effort: number;
  priorite?: number;
  description: string;
  /** Actions dont celle-ci dépend (depend_de sortant). */
  dependDe: string[];
  /** Actions qui dépendent de celle-ci (depend_de entrant). */
  requisePar: string[];
  /** Nom du thème racine (si ce point est un sous-thème) — affiché en détail. */
  theme?: string;
  /** Code du thème racine — sert au filtre par racine (Priorités). */
  racineCode?: string;
}

/** Toutes les tâches d'un sous-arbre de thèmes, groupées par feuille (roll-up).
 *  Un thème parent agrège les tâches de ses descendants ; une feuille renvoie les
 *  siennes. */
function tachesAgregees(
  n: NoeudTheme,
): { theme: string; taches: { code: string; nom: string }[] }[] {
  if (n.enfants.length === 0) {
    return n.taches.length ? [{ theme: n.nom, taches: n.taches }] : [];
  }
  return n.enfants.flatMap(tachesAgregees);
}

/** Vue « Domaines » : découpage DDD/MECE décidé par Claude (`domaines.md`),
 *  REPRÉSENTÉ en vrai WBS hiérarchique (Produit → thèmes → sous-thèmes, récursif).
 *  L'arbre ne contient QUE des thèmes ; les tâches s'affichent AU CLIC, dans le
 *  détail générique du parent (`PageDiagramme` → `DetailPanel`) — cette vue ne
 *  porte plus son propre état de sélection ni son propre panneau. */
function VueSitemap({
  donnees,
  selCode,
  onSelectionner,
}: {
  donnees: DonneesDomaines | null;
  selCode: string | null;
  onSelectionner: (t: NoeudTheme) => void;
}) {
  if (!donnees || donnees.racines.length === 0) {
    return (
      <p className="py-8 text-center text-sm text-muted">
        Aucun thème. Demande à Claude de découper le produit en thèmes /
        sous-thèmes métier (DDD, MECE) dans{" "}
        <code className="rounded bg-fg/10 px-1">.solo/idee/domaines.md</code>{" "}
        (blocs <code className="rounded bg-fg/10 px-1">::: theme</code>), puis
        « Synchroniser ».
      </p>
    );
  }
  const { racines, mece } = donnees;
  return (
    <div className="space-y-4">
      <p className="text-sm text-muted">
        WBS des <strong className="text-fg">thèmes métier</strong> (DDD). Clique un
        thème ou sous-thème pour sa description et ses tâches.
      </p>

      <MeceAlerte mece={mece} />

      <div className="overflow-auto rounded-lg border border-bord bg-surface2 p-4">
        {/* Racine « Produit » puis l'arbre récursif des thèmes. */}
        <NoeudWbs
          racine
          nom="Produit"
          enfants={racines}
          selCode={selCode}
          onSel={onSelectionner}
        />
      </div>
    </div>
  );
}

/** Un nœud du WBS + son sous-arbre, disposé en org-chart vertical : la boîte, un
 *  trait descendant, puis la rangée de ses enfants (chacun avec son propre trait).
 *  Toute boîte est cliquable (sauf la racine « Produit »). */
function NoeudWbs({
  nom,
  enfants,
  selCode,
  onSel,
  noeud,
  racine = false,
}: {
  nom: string;
  enfants: NoeudTheme[];
  selCode: string | null;
  onSel: (n: NoeudTheme) => void;
  noeud?: NoeudTheme;
  racine?: boolean;
}) {
  const actif = noeud != null && selCode === noeud.code;
  return (
    <div className="flex w-max flex-col items-center">
      {racine ? (
        <div className="border border-bord bg-surface px-4 py-2 font-bold whitespace-nowrap text-fg">
          {nom}
        </div>
      ) : (
        <TooltipRiche
          contenu={
            noeud && (
              <div className="space-y-1">
                <p className="font-semibold text-fg">{nom}</p>
                {noeud.description && <p className="text-fg">{noeud.description}</p>}
                <p className="text-muted">
                  {noeud.taches.length} tâche{noeud.taches.length > 1 ? "s" : ""}
                </p>
              </div>
            )
          }
        >
          <button
            type="button"
            onClick={() => noeud && onSel(noeud)}
            className={`min-w-32 border px-3 py-1.5 text-center whitespace-nowrap transition hover:border-sky-400 ${
              actif
                ? "border-sky-500 bg-sky-500/10 text-fg"
                : "border-sky-600 bg-sky-500 text-white"
            }`}
          >
            <span className="text-sm font-semibold">{nom}</span>
            {noeud && noeud.enfants.length === 0 && noeud.taches.length > 0 && (
              <span className="mt-0.5 block text-[11px] opacity-80">
                {noeud.taches.length} tâche{noeud.taches.length > 1 ? "s" : ""}
              </span>
            )}
          </button>
        </TooltipRiche>
      )}

      {enfants.length > 0 && (
        <>
          {/* Trait vertical du parent vers la barre horizontale. */}
          <div className="h-5 w-px bg-bord" />
          <div className="flex items-start">
            {enfants.map((e, i) => (
              <div key={e.code} className="flex flex-col items-center px-3">
                {/* Segment horizontal reliant les enfants (coupé aux extrémités). */}
                <div className="flex h-px w-full items-center">
                  <div
                    className={`h-px flex-1 ${i === 0 ? "bg-transparent" : "bg-bord"}`}
                  />
                  <div
                    className={`h-px flex-1 ${
                      i === enfants.length - 1 ? "bg-transparent" : "bg-bord"
                    }`}
                  />
                </div>
                {/* Trait vertical vers l'enfant. */}
                <div className="h-5 w-px bg-bord" />
                <NoeudWbs
                  nom={e.nom}
                  enfants={e.enfants}
                  selCode={selCode}
                  onSel={onSel}
                  noeud={e}
                />
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

/** Encart des écarts MECE / structure (rien affiché si le découpage est propre). */
function MeceAlerte({ mece }: { mece: ControleMece }) {
  const rien =
    mece.multiples.length === 0 &&
    mece.orphelines.length === 0 &&
    mece.inconnues.length === 0 &&
    mece.tachesHorsFeuille.length === 0 &&
    mece.parentsInvalides.length === 0;
  if (rien) return null;
  return (
    <div className="space-y-1 border border-amber-400/50 bg-amber-500/10 p-3 text-xs text-amber-700 dark:text-amber-300">
      <p className="flex items-center gap-1.5 font-semibold">
        <AlertTriangle className="h-3.5 w-3.5" /> Écarts MECE / structure
      </p>
      {mece.orphelines.length > 0 && (
        <p>
          <strong>Non exhaustif</strong> — tâche(s) retenue(s) dans aucun thème :{" "}
          {mece.orphelines.join(", ")}.
        </p>
      )}
      {mece.multiples.length > 0 && (
        <p>
          <strong>Non exclusif</strong> — tâche(s) dans plusieurs feuilles :{" "}
          {mece.multiples.join(", ")}.
        </p>
      )}
      {mece.tachesHorsFeuille.length > 0 && (
        <p>
          <strong>Tâches hors feuille</strong> — thème(s) portant des tâches malgré
          des sous-thèmes : {mece.tachesHorsFeuille.join(", ")}.
        </p>
      )}
      {mece.parentsInvalides.length > 0 && (
        <p>
          <strong>Parent invalide / cycle</strong> :{" "}
          {mece.parentsInvalides.join(", ")}.
        </p>
      )}
      {mece.inconnues.length > 0 && (
        <p>
          <strong>Codes inconnus</strong> — listés mais introuvables :{" "}
          {mece.inconnues.join(", ")}.
        </p>
      )}
    </div>
  );
}

/** Matrice Impact × Effort : repère plein cadre (≈ 3/4 hauteur, pleine largeur)
 *  sur 4 quadrants (quick wins en haut à gauche). Clic sur un point → détail.
 *  Impact et effort sont DÉCIDÉS par Claude ; Solo ne fait que placer. */
function VueMatrice({
  points,
  selCode,
  onSelectionner,
}: {
  points: PointMatrice[] | null;
  selCode: string | null;
  onSelectionner: (p: PointMatrice) => void;
}) {
  if (!points || points.length === 0) {
    return (
      <p className="py-8 text-center text-sm text-muted">
        Aucune donnée de priorité. Renseigne des éléments avec{" "}
        <code className="rounded bg-fg/10 px-1">impact</code> et{" "}
        <code className="rounded bg-fg/10 px-1">effort</code>, puis
        « Synchroniser ».
      </p>
    );
  }
  // Position en POURCENTAGE (les points/badges sont du HTML absolu par-dessus le
  // fond : pas de déformation malgré l'étirement du repère). Marge PAD %.
  const max = 5;
  const PAD = 8;
  const gx = (effort: number) => PAD + (effort / max) * (100 - 2 * PAD); // % gauche
  const gy = (impact: number) => PAD + (1 - impact / max) * (100 - 2 * PAD); // % haut
  return (
    <div className="space-y-3">
      <p className="text-sm text-muted">
        Matrice <span className="font-medium text-fg">Impact × Effort</span> — les{" "}
        <span className="text-emerald-500">quick wins</span> (haut-gauche) d'abord.
      </p>
      {/* Sous 640 px les étiquettes se chevauchent : la matrice garde sa
          largeur et défile, plutôt que de devenir illisible (téléphone). */}
      <div className="overflow-x-auto rounded-lg border border-bord bg-surface2 p-4">
        {/* Repère : 4 zones colorées (grille 2×2) + points/badges en overlay. */}
        <div
          className="relative w-full min-w-160 overflow-hidden rounded"
          style={{ height: "60vh" }}
        >
          {/* Zones (2×2). haut-gauche = quick wins. */}
          <div className="absolute inset-0 grid grid-cols-2 grid-rows-2">
            <div className="bg-emerald-500/15" />
            <div className="bg-sky-500/10" />
            <div className="bg-amber-500/10" />
            <div className="bg-rose-500/10" />
          </div>
          {/* Libellés de zone. */}
          <span className="absolute left-2 top-1.5 text-[11px] font-semibold text-emerald-600">Quick wins</span>
          <span className="absolute right-2 top-1.5 text-[11px] text-sky-600">Gros projets</span>
          <span className="absolute bottom-1.5 left-2 text-[11px] text-amber-600">À combler</span>
          <span className="absolute bottom-1.5 right-2 text-[11px] text-rose-600">Ingrat</span>
          {/* Axes médians. */}
          <div className="absolute inset-y-0 left-1/2 w-px -translate-x-1/2 bg-bord" />
          <div className="absolute inset-x-0 top-1/2 h-px -translate-y-1/2 bg-bord" />
          {/* Points + badge nom à côté. */}
          {points.map((p, i) => {
            const actif = selCode === p.code;
            const versGauche = gx(p.effort) > 60; // badge à gauche si point à droite
            return (
              <TooltipRiche
                key={i}
                contenu={
                  <div className="space-y-1">
                    <p className="font-semibold text-fg">{p.nom}</p>
                    <p className="text-muted">
                      Impact {p.impact}/5 · Effort {p.effort}/5
                      {p.theme ? ` · ${p.theme}` : ""}
                    </p>
                    {p.description && <p className="text-fg">{p.description}</p>}
                  </div>
                }
              >
                <button
                  type="button"
                  onClick={() => onSelectionner(p)}
                  className="absolute flex -translate-x-1/2 -translate-y-1/2 items-center gap-1.5"
                  style={{ left: `${gx(p.effort)}%`, top: `${gy(p.impact)}%`, flexDirection: versGauche ? "row-reverse" : "row" }}
                >
                  <span
                    className={`block rounded-full border-2 border-white shadow ${actif ? "h-4 w-4 bg-sky-700" : "h-3 w-3 bg-sky-500"}`}
                  />
                  <span
                    className={`whitespace-nowrap rounded-full px-2 py-0.5 text-[11px] font-medium shadow-sm ${
                      actif ? "bg-sky-600 text-white" : "border border-bord bg-surface text-fg"
                    }`}
                  >
                    {p.nom}
                    {p.priorite != null ? ` · P${p.priorite}` : ""}
                  </span>
                </button>
              </TooltipRiche>
            );
          })}
        </div>
        <div className="mt-2 flex justify-between text-xs text-muted">
          <span>↑ Impact</span>
          <span>Effort →</span>
        </div>
      </div>
    </div>
  );
}

/** Convertit un nœud de mind map en `DetailNoeud` générique (`PageDiagramme`) :
 *  titre/sous-titre à part, tout le reste (capacités, intérêts, blocages,
 *  blocs riches, « implique ») empaqueté en `contenu`. Seule fonction de
 *  conversion pour les 4 vues de cette page — pas une par vue. */
function detailDeMindNoeud(noeud: MindNoeud): DetailNoeud {
  const enfants = noeud.enfants ?? [];
  const details = noeud.details ?? [];
  return {
    id: noeud.code ?? noeud.nom,
    titre: (
      <span className="flex items-center gap-2">
        {noeud.logo && (
          <img src={noeud.logo} alt="" className="h-5 w-5 object-contain" />
        )}
        {noeud.icone && <span className="text-lg">{noeud.icone}</span>}
        {noeud.nom}
        {noeud.type && (
          <span className="rounded-full bg-fg/10 px-2 py-0.5 text-[11px] font-normal text-muted">
            {noeud.type}
          </span>
        )}
      </span>
    ),
    sousTitre: noeud.code,
    description: noeud.description,
    contenu: (
      <>
        {noeud.capacites && noeud.capacites.length > 0 && (
          <div>
            <div className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-muted">
              <Sparkles className="h-3.5 w-3.5" /> Ce que ça permet
            </div>
            <ul className="flex flex-wrap gap-1.5">
              {noeud.capacites.map((c, i) => (
                <li
                  key={i}
                  className="rounded-full bg-sky-500/10 px-2.5 py-1 text-xs text-sky-700 dark:text-sky-300"
                >
                  {c}
                </li>
              ))}
            </ul>
          </div>
        )}

        {noeud.interets && noeud.interets.length > 0 && (
          <div>
            <div className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-muted">
              <Check className="h-3.5 w-3.5 text-emerald-500" /> Ce qui nous
              intéresse
            </div>
            <ul className="space-y-1 text-sm text-fg">
              {noeud.interets.map((it, i) => (
                <li key={i} className="flex gap-2">
                  <span className="text-emerald-500">•</span>
                  <span>{it}</span>
                </li>
              ))}
            </ul>
          </div>
        )}

        {noeud.blocages && noeud.blocages.length > 0 && (
          <div className="rounded-lg border border-amber-400/40 bg-amber-500/10 p-2.5">
            <div className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-amber-700 dark:text-amber-300">
              <AlertTriangle className="h-3.5 w-3.5" /> Points de blocage
              (tests)
            </div>
            <ul className="space-y-1 text-sm text-fg">
              {noeud.blocages.map((b, i) => (
                <li key={i} className="flex gap-2">
                  <span className="text-amber-500">⚠</span>
                  <span>{b}</span>
                </li>
              ))}
            </ul>
          </div>
        )}

        {details.length > 0 && (
          <div className="space-y-3">
            {details.map((d, i) => (
              <RenduElement
                key={i}
                noeud={{
                  id: -1 - i,
                  type_code: d.type,
                  cle: null,
                  props: d.props ?? {},
                  corps: d.corps ?? "",
                  enfants: [],
                }}
              />
            ))}
          </div>
        )}

        {enfants.length > 0 && (
          <div>
            <div className="mb-1 text-xs font-medium text-muted">Implique</div>
            <ul className="flex flex-wrap gap-1.5">
              {enfants.map((e, i) => (
                <li
                  key={i}
                  className="rounded-full border border-bord px-2 py-0.5 text-xs text-fg"
                >
                  {e.nom}
                </li>
              ))}
            </ul>
          </div>
        )}
      </>
    ),
  };
}

/** Idem pour un thème du WBS (`VueSitemap`) : description + tâches agrégées. */
function detailDeTheme(
  theme: NoeudTheme,
  taches: { theme: string; taches: { code: string; nom: string }[] }[],
): DetailNoeud {
  const total = taches.reduce((s, g) => s + g.taches.length, 0);
  return {
    id: theme.code,
    titre: theme.nom,
    description: theme.description || undefined,
    contenu: (
      <div>
        <p className="mb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">
          Tâches ({total})
        </p>
        {taches.length === 0 ? (
          <p className="text-sm text-muted italic">
            Aucune tâche rattachée à ce thème.
          </p>
        ) : (
          <div className="space-y-2">
            {taches.map((g, i) => (
              <div key={i}>
                {theme.enfants.length > 0 && (
                  <p className="text-xs font-semibold text-fg">{g.theme}</p>
                )}
                <ul className="space-y-1 text-sm text-fg">
                  {g.taches.map((t, j) => (
                    <li key={j} className="flex gap-2">
                      <span className="text-sky-500">•</span>
                      {t.nom}
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        )}
      </div>
    ),
  };
}

/** Idem pour un point de la matrice Impact × Effort (`VueMatrice`). */
function detailDePoint(p: PointMatrice): DetailNoeud {
  const quadrant =
    p.impact >= 3 && p.effort <= 2
      ? "Quick win"
      : p.impact >= 3
        ? "Gros projet"
        : p.effort <= 2
          ? "À combler"
          : "Ingrat";
  return {
    id: p.code,
    titre: p.nom,
    sousTitre: p.code || undefined,
    description: p.description || undefined,
    contenu: (
      <>
        <div className="flex flex-wrap gap-2 text-sm">
          <span className="rounded-full bg-sky-500/10 px-2.5 py-1 text-sky-700 dark:text-sky-300">
            Impact {p.impact}/5
          </span>
          <span className="rounded-full bg-amber-500/10 px-2.5 py-1 text-amber-700 dark:text-amber-300">
            Effort {p.effort}/5
          </span>
          {p.priorite != null && (
            <span className="rounded-full bg-emerald-500/10 px-2.5 py-1 text-emerald-700 dark:text-emerald-300">
              Priorité {p.priorite}
            </span>
          )}
          <span className="rounded-full bg-fg/10 px-2.5 py-1 text-muted">
            {quadrant}
          </span>
        </div>

        {p.theme && (
          <p className="text-sm text-muted">
            Thème : <span className="font-medium text-fg">{p.theme}</span>.
          </p>
        )}

        <div className="grid gap-3 sm:grid-cols-2">
          <div>
            <div className="mb-1 text-xs font-medium text-muted">
              Dépend de
            </div>
            {p.dependDe.length > 0 ? (
              <ul className="space-y-1 text-sm text-fg">
                {p.dependDe.map((d, i) => (
                  <li key={i} className="flex gap-2">
                    <span className="text-amber-500">←</span>
                    {d}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-sm text-muted italic">
                aucune (tâche de départ)
              </p>
            )}
          </div>
          <div>
            <div className="mb-1 text-xs font-medium text-muted">
              Requise par
            </div>
            {p.requisePar.length > 0 ? (
              <ul className="space-y-1 text-sm text-fg">
                {p.requisePar.map((d, i) => (
                  <li key={i} className="flex gap-2">
                    <span className="text-sky-500">→</span>
                    {d}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-sm text-muted italic">
                aucune (tâche finale)
              </p>
            )}
          </div>
        </div>
      </>
    ),
  };
}

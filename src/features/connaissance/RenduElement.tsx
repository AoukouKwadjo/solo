import { lazy, Suspense } from "react";

import { Markdown } from "../../components/Markdown";
import { Zoomable } from "../../components/Zoomable";
import {
  Arborescence,
  Badge,
  Card,
  LienCta,
  Sitemap,
  Swimlane,
  Tableau,
  Tabs,
  Treemap,
} from "./composants/blocs";
import { Kanban, Sprint } from "./composants/metier";
import { Verification } from "./composants/Verification";
import { Fishbone, type FishboneData } from "../idee/composants/Fishbone";
import { MindMap, type MindMapData } from "../idee/composants/MindMap";
import { TechnologieGraphe } from "../project-detail/TechnologieGraphe";

// Mermaid est lourd (~1 Mo) : chargé à la demande, uniquement quand un projet
// rend réellement un diagramme.
const Diagramme = lazy(() =>
  import("./composants/Diagramme").then((m) => ({ default: m.Diagramme })),
);

export interface NoeudConnaissance {
  id: number;
  type_code: string;
  cle: string | null;
  props: Record<string, unknown>;
  corps: string;
  enfants: NoeudConnaissance[];
}

function StatCard({ props }: { props: Record<string, unknown> }) {
  const couleur =
    typeof props.couleur === "string" ? props.couleur : "#6366f1";
  return (
    <div className="inline-block min-w-40 rounded-xl border border-bord bg-surface2 p-4">
      <div className="text-[11px] font-semibold tracking-wide text-muted uppercase">
        {String(props.label ?? "")}
      </div>
      <div className="text-3xl font-bold" style={{ color: couleur }}>
        {String(props.valeur ?? "—")}
      </div>
    </div>
  );
}

function Lancement({ props }: { props: Record<string, unknown> }) {
  const cmds = Array.isArray(props.commandes) ? props.commandes : [];
  return (
    <div className="rounded-xl border border-bord bg-surface2 p-4">
      <div className="mb-2 text-[11px] font-semibold tracking-wide text-muted uppercase">
        Lancement
      </div>
      <ul className="space-y-1 text-sm">
        {cmds.map((c, i) => {
          const cmd = c as Record<string, unknown>;
          return (
            <li key={i} className="flex items-center gap-2">
              <span
                className={`h-2 w-2 shrink-0 rounded-full ${
                  cmd.auto ? "bg-emerald-400" : "bg-zinc-400"
                }`}
              />
              <code className="rounded bg-fg/10 px-1 text-xs">
                {String(cmd.cmd ?? "")}
              </code>
              <span className="text-xs text-muted">{String(cmd.code ?? "")}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Les blocs qui sont des figures : ils se zooment (`Zoomable`). Dans une page
 *  de diagramme, déjà zoomable, ils n'ajoutent pas un second jeu de boutons. */
const FIGURES = new Set([
  "arborescence", "arbre", "sitemap", "plan-site", "treemap",
  "swimlane", "bpmn", "couloirs", "diagramme", "flux", "git-graph",
  "fishbone", "ishikawa", "mindmap", "carte-mentale",
  "technos", "stack", "technologies", "choix-technologie", "choix-technologies",
]);

/** Registre `type → composant`. Tout le rendu est piloté par les props/corps
 *  de la connaissance (« UI customisable depuis la connaissance »). Type inconnu
 *  = repli gracieux. `cwd` = chemin du projet, propagé aux runner-elements. */
export function RenduElement({
  noeud,
  cwd,
}: {
  noeud: NoeudConnaissance;
  cwd?: string;
}) {
  const { type_code, props, corps, enfants } = noeud;

  let contenu;
  switch (type_code) {
    case "titre":
      contenu = <h2 className="text-lg font-bold text-fg">{corps}</h2>;
      break;
    case "carte-stat":
      contenu = <StatCard props={props} />;
      break;
    case "lancement":
      contenu = <Lancement props={props} />;
      break;
    case "card":
    case "carte":
      contenu = <Card props={props} corps={corps} />;
      break;
    case "badge":
      contenu = <Badge props={props} />;
      break;
    case "tabs":
    case "onglets":
      contenu = <Tabs props={props} />;
      break;
    case "lien":
    case "cta":
      contenu = <LienCta props={props} />;
      break;
    case "arborescence":
    case "arbre":
      contenu = <Arborescence props={props} />;
      break;
    case "sitemap":
    case "plan-site":
      contenu = <Sitemap props={props} />;
      break;
    case "treemap":
      contenu = <Treemap props={props} />;
      break;
    case "swimlane":
    case "bpmn":
    case "couloirs":
      contenu = <Swimlane props={props} />;
      break;
    case "diagramme":
    case "flux":
    case "git-graph":
      contenu = (
        <Suspense
          fallback={
            <div className="rounded-lg border border-bord bg-surface2 p-3 text-xs text-muted">
              Chargement du diagramme…
            </div>
          }
        >
          <Diagramme corps={corps} />
        </Suspense>
      );
      break;
    case "verification":
      contenu = <Verification props={props} cwd={cwd} />;
      break;
    case "fishbone":
    case "ishikawa":
      contenu = <Fishbone data={props as unknown as FishboneData} />;
      break;
    case "mindmap":
    case "carte-mentale":
      contenu = <MindMap data={props as unknown as MindMapData} />;
      break;
    // Graphe des technologies en couches (logos résolus par Solo). Le bloc porte
    // `couches` en props ; Solo choisit le vrai logo depuis le nom, sinon icône.
    case "technos":
    case "stack":
    case "technologies":
    case "choix-technologie":
    case "choix-technologies":
      contenu = <TechnologieGraphe couches={props.couches} />;
      break;
    case "kanban":
      contenu = <Kanban props={props} />;
      break;
    case "sprint":
      contenu = <Sprint props={props} />;
      break;
    case "tableau":
      contenu = <Tableau props={props} corps={corps} />;
      break;
    case "decision":
      contenu = (
        <div className="rounded-lg border-l-4 border-indigo-400 bg-surface2 p-3">
          <Markdown>{corps}</Markdown>
        </div>
      );
      break;
    case "analyse":
    case "narratif":
    case "doc":
    case "note":
      contenu = <Markdown>{corps}</Markdown>;
      break;
    default:
      contenu = (
        <div className="rounded border border-dashed border-bord p-2">
          <div className="text-[10px] text-muted uppercase">{type_code}</div>
          {corps && <Markdown>{corps}</Markdown>}
        </div>
      );
  }

  return (
    <div>
      {FIGURES.has(type_code) ? <Zoomable>{contenu}</Zoomable> : contenu}
      {enfants.length > 0 && (
        <div className="mt-2 space-y-2 pl-3">
          {enfants.map((e) => (
            <RenduElement key={e.id} noeud={e} cwd={cwd} />
          ))}
        </div>
      )}
    </div>
  );
}

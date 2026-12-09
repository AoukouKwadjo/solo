import { useMemo, useState } from "react";
import {
  Background,
  Controls,
  ReactFlow,
  type Edge,
  type Node,
} from "@xyflow/react";
import dagre from "dagre";
import "@xyflow/react/dist/style.css";
import { presentationApi } from "../../../lib/bridge-api";
import { PageDiagramme, type DetailNoeud } from "../../../components/PageDiagramme";
import { TooltipRiche } from "../../../components/ui";
import { CAPACITES_CLIENT, type Carte, type NoeudCarte } from "../types";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { EnCours } from "./commun";
import { TuileErreur } from "../../../components/TuileErreur";

// Cible `carte-graphe` — le graphe se montre lui-même (`intra-carte-du-projet`).
//
// La plus lourde des cibles, donc la mieux servie par le chargement paresseux :
// React Flow et dagre ne sont téléchargés que si cette vue est retenue.
//
// ## Pourquoi dagre et pas un layout par simulation
//
// L'idéation exige que le même contexte donne le même écran, **toujours**. Un
// placement force-directed part d'une graine aléatoire : deux ouvertures, deux
// dessins. `dagre` est hiérarchique et déterministe — même graphe, mêmes
// coordonnées, à chaque fois.
//
// Le cœur ne fournit aucune coordonnée (un test structurel le vérifie) : il rend
// la structure, le client la dispose.

const LARGEUR = 190;
const HAUTEUR = 44;

function disposer(carte: Carte): { noeuds: Node[]; aretes: Edge[] } {
  const g = new dagre.graphlib.Graph();
  g.setDefaultEdgeLabel(() => ({}));
  g.setGraph({ rankdir: "LR", nodesep: 18, ranksep: 90 });

  for (const n of carte.noeuds) {
    g.setNode(n.id, { width: LARGEUR, height: HAUTEUR });
  }
  // Les orphelins n'ont pas d'arête : dagre les empile dans une colonne à part,
  // ce qui les rend visibles comme tels sans qu'on ait à les styler autrement.
  for (const a of carte.aretes) {
    if (g.hasNode(a.de) && g.hasNode(a.vers)) g.setEdge(a.de, a.vers);
  }
  dagre.layout(g);

  const noeuds: Node[] = carte.noeuds.map((n) => {
    const place = g.node(n.id);
    const limite = n.degres !== null && n.degres >= carte.degres_max;
    return {
      id: n.id,
      position: {
        x: (place?.x ?? 0) - LARGEUR / 2,
        y: (place?.y ?? 0) - HAUTEUR / 2,
      },
      data: {
        label: (
          <TooltipRiche
            contenu={
              <div className="space-y-1">
                <p className="font-semibold text-fg">{n.libelle}</p>
                <p className="text-muted">
                  {n.genre}
                  {n.degres !== null
                    ? ` · ${n.degres} geste${n.degres > 1 ? "s" : ""}`
                    : ""}
                </p>
                {n.orphelin && (
                  <p className="text-red-500">Rangé nulle part.</p>
                )}
              </div>
            }
          >
            <div className="flex flex-col items-start gap-0.5 text-left">
              <span className="truncate text-[11px] font-medium">{n.libelle}</span>
              <span className="flex items-center gap-1 text-[9px] text-muted">
                {n.genre}
                {n.degres !== null && (
                  <span className={limite ? "text-amber-500" : ""}>
                    · {n.degres} geste{n.degres > 1 ? "s" : ""}
                  </span>
                )}
                {n.orphelin && <span className="text-red-500">· nulle part</span>}
                {n.cran && n.cran !== "plein" && <span>· {n.cran}</span>}
              </span>
            </div>
          </TooltipRiche>
        ),
      },
      style: {
        width: LARGEUR,
        height: HAUTEUR,
        padding: "4px 8px",
        fontSize: 11,
        cursor: "pointer",
        border: `1px solid ${
          n.orphelin ? "#ef4444" : limite ? "#f59e0b" : "var(--c-bord)"
        }`,
        background: "var(--c-surface2)",
        color: "var(--c-fg)",
      },
    };
  });

  const aretes: Edge[] = carte.aretes.map((a, i) => ({
    id: `a${i}`,
    source: a.de,
    target: a.vers,
    animated: false,
    style:
      a.lien === "vers-le-brut"
        ? { stroke: "#6366f1", strokeDasharray: "4 3" }
        : { stroke: "var(--c-bord)" },
    label: a.lien === "vers-le-brut" ? "source" : undefined,
    labelStyle: { fontSize: 9, fill: "#6366f1" },
  }));

  return { noeuds, aretes };
}

/** Le détail affiché dans le panneau, à partir des données déjà en mémoire —
 *  aucun aller-retour réseau supplémentaire au clic. */
function detailDe(n: NoeudCarte): DetailNoeud {
  const lignes = [
    `| Attribut | Valeur |`,
    `|---|---|`,
    `| Genre | ${n.genre} |`,
    `| Distance | ${n.degres !== null ? `${n.degres} geste${n.degres > 1 ? "s" : ""}` : "—"} |`,
    `| Cran | ${n.cran ?? "—"} |`,
  ];
  if (n.orphelin) {
    lignes.push("", ":alerte: Ce sujet n'apparaît sur aucune page du projet.");
  }
  if (n.chemin.length > 0) {
    lignes.push("", "**Chemin :**", "", ...n.chemin.map((c) => `1. ${c}`));
  }
  return {
    titre: n.libelle,
    sousTitre: n.id,
    description: lignes.join("\n"),
  };
}

export default function CarteGraphe({ projetId, montre }: ProprietesCible) {
  const { donnees, erreur } = useDonnees(
    () => presentationApi.carte(projetId, "examen", CAPACITES_CLIENT),
    [projetId],
  );

  const [selectionne, setSelectionne] = useState<string | null>(null);

  const dispose = useMemo(() => (donnees ? disposer(donnees) : null), [donnees]);

  if (erreur) return <TuileErreur erreur={erreur} compacte />;
  if (!donnees || !dispose) return <EnCours />;

  const noeudSelectionne = donnees.noeuds.find((n) => n.id === selectionne) ?? null;

  const entete = [
    `**${donnees.noeuds.length}** nœuds · borne **${donnees.degres_max}** gestes`,
    donnees.orphelins.length > 0
      ? `:alerte: **${donnees.orphelins.length}** rangé nulle part`
      : null,
    donnees.hors_portee.length > 0
      ? `:alerte: **${donnees.hors_portee.length}** hors de portée`
      : null,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <PageDiagramme
      titre={montre.libelle}
      description={`${entete}

Cliquez un nœud pour voir son détail — distance, chemin, et ce qui le rend hors de portée le cas échéant.`}
      detail={noeudSelectionne ? detailDe(noeudSelectionne) : null}
      onFermerDetail={() => setSelectionne(null)}
    >
      <ReactFlow
        nodes={dispose.noeuds}
        edges={dispose.aretes}
        onNodeClick={(_e, node) => setSelectionne(node.id)}
        fitView
        nodesDraggable={false}
        proOptions={{ hideAttribution: true }}
      >
        <Background gap={16} size={1} color="var(--c-bord)" />
        <Controls showInteractive={false} />
      </ReactFlow>
    </PageDiagramme>
  );
}

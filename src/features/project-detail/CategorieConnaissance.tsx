import { useEffect, useMemo, useState } from "react";
import { Button } from "../../components/ui";
import {
  Database,
  FolderTree,
  Layers,
  RefreshCw,
  TerminalSquare,
  type LucideIcon,
} from "lucide-react";

import { Markdown } from "../../components/Markdown";
import { Pliable } from "../../components/Pliable";
import { SurfaceCard } from "../../components/SurfaceCard";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
// import { useWindowsStore } from "../../stores/windows";
import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import { RenduElement, type NoeudConnaissance } from "../connaissance/RenduElement";
import { categorieDe, titreCategorie } from "../windows/pages-projet";
import { TechnologieGraphe } from "./TechnologieGraphe";
import { ScriptsProjet } from "./ScriptsProjet";
import { useRevision } from "../../stores/connaissance";

interface Props {
  projetId: number;
  categorie: string;
}

const ICONES: Record<string, LucideIcon> = {
  stack: Layers,
  db: Database,
  architecture: FolderTree,
  script: TerminalSquare,
};

function titreNoeud(node: NoeudConnaissance): string {
  const nom = node.cle ?? categorieDe(node.type_code);
  return nom.charAt(0).toUpperCase() + nom.slice(1);
}

/** Corps brut SVG (graphe/diagramme exporté) : un fichier `.svg` de `.solo/` est
 *  ingéré tel quel — on l'affiche en SVG plutôt qu'en markdown échappé. */
function estSvg(corps: string): boolean {
  const t = corps.trimStart();
  return t.startsWith("<svg") || t.startsWith("<?xml");
}

/** Carte d'un élément racine de la catégorie : titre + graphe techno éventuel
 *  (props `couches`) + corps (SVG/markdown) + blocs enfants (diagramme,
 *  arborescence…) rendus par le moteur de connaissance. */
function CarteNoeud({ node, cwd }: { node: NoeudConnaissance; cwd?: string }) {
  const couches = node.props.couches;
  const aGraphe = Array.isArray(couches) && couches.length > 0;
  const enfants = aGraphe
    ? node.enfants.filter((e) => e.type_code !== "diagramme")
    : node.enfants;

  // SECURITY: le SVG vient du `.solo/` du projet (contenu local maîtrisé, pas une
  // entrée réseau) ; on le rend en `dangerouslySetInnerHTML` pour les graphes exportés.
  return (
    <Pliable titre={titreNoeud(node)}>
      <div className="space-y-3">
        {aGraphe && <TechnologieGraphe couches={couches} />}
        {node.corps &&
          (estSvg(node.corps) ? (
            <div
              className="flex justify-center overflow-auto border border-bord bg-surface2 p-3 [&_svg]:max-w-full"
              dangerouslySetInnerHTML={{ __html: node.corps }}
            />
          ) : (
            <div className="text-sm leading-relaxed text-muted [&_strong]:text-fg">
              <Markdown>{node.corps}</Markdown>
            </div>
          ))}
        {enfants.map((e) => (
          <RenduElement key={e.id} noeud={e} cwd={cwd} />
        ))}
      </div>
    </Pliable>
  );
}

/** Page générique d'une grande catégorie de connaissance (stack, db,
 *  architecture, script…). Un onglet du title bar par catégorie présente ; le
 *  rendu reste piloté par la connaissance et cohérent avec les autres pages. */
export function CategorieConnaissance({ projetId, categorie }: Props) {
  const projet = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  // const ouvrir = useWindowsStore((s) => s.ouvrir);
  const notifier = useNotificationsStore((s) => s.notifier);

  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [sync, setSync] = useState(false);

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  const noeuds = useMemo(
    () =>
      construireArbre(elements).filter(
        (n) => categorieDe(n.type_code) === categorie,
      ),
    [elements, categorie],
  );

  if (!projet) {
    return <p className="p-6 text-sm text-muted">Ce projet n'existe plus.</p>;
  }

  const Icon = ICONES[categorie] ?? Layers;

  // Synchro CIBLÉE : ne réingère que `.solo/<categorie>/`, pas tout le projet.
  const synchroniser = () => {
    setSync(true);
    connaissanceApi
      .ingererCategorie(projetId, categorie)
      .then((n) => {
        notifier(`${n} fichier(s) « ${categorie} » synchronisé(s).`, "succes");
        return connaissanceApi.lister(projetId);
      })
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setSync(false));
  };

  return (
    <div className="h-full overflow-y-auto bg-surface p-6">
      <SurfaceCard className="mb-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-3">
            <span className="flex h-12 w-12 shrink-0 items-center justify-center bg-violet-500/15 text-violet-500">
              <Icon className="h-6 w-6" />
            </span>
            <div className="min-w-0">
              <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                {projet.nom}
              </p>
              <h1 className="text-xl font-bold text-fg">{titreCategorie(categorie)}</h1>
              <p className="text-xs text-muted">
                Connaissance de la catégorie « {categorie} » (`.solo/{categorie}/`).
              </p>
            </div>
          </div>
          <div className="flex flex-wrap gap-2">
            
            <Button color="light" size="sm" onClick={synchroniser} disabled={sync}>
              <RefreshCw className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
              Synchroniser
            </Button>
          </div>
        </div>
      </SurfaceCard>

      {noeuds.length === 0 ? (
        <SurfaceCard>
          <div className="flex flex-col items-center justify-center gap-2 py-12 text-center">
            <Icon className="h-10 w-10 text-muted/50" />
            <p className="text-sm font-medium text-fg">Aucune connaissance ici</p>
            <p className="text-xs text-muted">
              Renseignez <code className="rounded bg-fg/10 px-1">.solo/{categorie}/</code>{" "}
              puis « Synchroniser ».
            </p>
          </div>
        </SurfaceCard>
      ) : categorie === "script" ? (
        // Scripts : cards de lancement (séquences + boutons + icônes), comme la Fiche.
        <ScriptsProjet projet={projet} scripts={noeuds} />
      ) : (
        <div className="space-y-4">
          {noeuds.map((n) => (
            <CarteNoeud key={n.id} node={n} cwd={projet.chemin} />
          ))}
        </div>
      )}
    </div>
  );
}

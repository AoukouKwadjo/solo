import { useMemo, type ReactNode } from "react";
import { Info } from "lucide-react";
import { Card, DetailPanel, Tabs, TabsList, TabsTrigger } from "./ui";
import { Markdown } from "./Markdown";
import { Pliable } from "./Pliable";
import { Zoomable } from "./Zoomable";
import { FournisseurDetail, type DetailDiagramme } from "./detail-diagramme";

// Le patron d'une page qui montre un graphe ou un diagramme.
//
// Règle du produit : une page de diagramme **ne sert qu'à ça** — pas de
// tableau d'à côté, pas de fiche mêlée au graphe. Un seul niveau de
// structuration — pas de galerie (cards empilées) DANS la galerie que le
// module affiche déjà.
//
//   1. UNE section repliable (`Pliable`) tout en haut, qui porte TOUT l'en-tête
//      de la page sur **une seule ligne** : titre, filtres/sélecteurs, boutons
//      (`actions`). Sa zone dépliée porte la description générale — celle qui
//      n'est liée à aucun nœud. Rien de cette prose n'entre dans la carte du
//      diagramme.
//   2. La carte du diagramme. Plusieurs visualisations (ex. Technologie :
//      diagramme + technos + tableau) → des tabs DANS cette carte, nommées par
//      le titre que Claude a écrit, jamais des cards empilées.
//   3. Le détail d'un nœud cliqué, dans le `DetailPanel` À GAUCHE, en flux
//      (jamais en superposition) : cliquer redistribue la largeur, rien n'est
//      caché. Fermeture par son bouton seulement.
//
// **Un seul panneau de détail par page.** Les blocs de diagramme rendus à
// l'intérieur (swimlane, treemap…) n'affichent pas le leur : ils remontent le
// nœud cliqué par `FournisseurDetail`, et c'est cette page qui le montre.

export interface DetailNoeud {
  /** Identifiant stable du nœud (code, clé…) — permet à la page appelante de
   *  savoir CE QUI est actuellement sélectionné, pour l'illuminer dans le
   *  diagramme. Absent de l'affichage : c'est `titre`/`sousTitre` qui montrent
   *  quelque chose à l'utilisateur, `id` ne sert qu'au code appelant. */
  id?: string;
  titre: ReactNode;
  sousTitre?: ReactNode;
  /** Markdown : gère nativement tableaux, listes, gras (GFM) et icônes
   *  inline (`:info:`, `:alerte:`…) via l'extension du composant `Markdown`. */
  description?: string;
  contenu?: ReactNode;
}

/** Une visualisation parmi plusieurs pour le même diagramme. */
export interface VueDiagramme {
  code: string;
  libelle: string;
  contenu: ReactNode;
}

export interface PageDiagrammeProps {
  /** Titre de la page, affiché dans l'en-tête de la section Description — il
   *  n'y a pas de bandeau de titre séparé. */
  titre: ReactNode;
  /** Badges collés au titre, au DÉBUT de l'en-tête. */
  badges?: ReactNode;
  /** Filtres/sélecteurs, au MILIEU de l'en-tête de la section Description. */
  filtres?: ReactNode;
  /** Boutons d'action, à la FIN de cet en-tête. */
  actions?: ReactNode;
  /** Description GÉNÉRALE du diagramme (pas liée à un nœud) — zone dépliée. */
  description: string;
  descriptionRepliee?: boolean;
  /** Le diagramme, quand il n'a qu'une seule visualisation. */
  children?: ReactNode;
  /** Plusieurs visualisations du même diagramme → tabs dans la carte. */
  vues?: VueDiagramme[];
  vueActive?: string;
  onChangerVue?: (code: string) => void;
  /** Le nœud actuellement sélectionné, ou `null` si le panneau est fermé. */
  detail: DetailNoeud | null;
  onFermerDetail: () => void;
  /** Reçoit le nœud cliqué DANS un bloc de diagramme (swimlane, treemap…).
   *  Sans ce rappel, ces blocs gardent leur panneau interne. */
  onDetailBloc?: (d: DetailDiagramme | null) => void;
}

export function PageDiagramme({
  titre,
  badges,
  filtres,
  actions,
  description,
  descriptionRepliee = true,
  children,
  vues,
  vueActive,
  onChangerVue,
  detail,
  onFermerDetail,
  onDetailBloc,
}: PageDiagrammeProps) {
  const plusieursVues = vues && vues.length > 1;
  const vueCourante = vues?.length
    ? (vues.find((v) => v.code === vueActive) ?? vues[0])
    : null;

  const canal = useMemo(
    () =>
      onDetailBloc
        ? { courant: detail?.id ?? null, montrer: onDetailBloc }
        : null,
    [onDetailBloc, detail?.id],
  );

  const corps = (
    <div className="flex h-full flex-col gap-3 p-4">
      {/* La section Description ne prend JAMAIS plus de la moitié de la page :
          au-delà, elle chasserait le diagramme hors de l'écran. Son contenu
          défile alors, barre visible. */}
      <Pliable
        className="flex max-h-1/2 shrink-0 flex-col overflow-hidden"
        titre={titre}
        icone={<Info className="h-4 w-4 text-muted" />}
        badges={badges}
        filtres={filtres}
        actions={actions}
        defautOuvert={!descriptionRepliee}
      >
        <div className="defilant h-full overflow-y-auto">
          <Markdown>{description}</Markdown>
        </div>
      </Pliable>

      {/* Rangée : détail (s'il y a une sélection) puis diagramme. Flex, pas de
          superposition — le diagramme se redimensionne, rien n'est caché. */}
      <div className="flex min-h-0 flex-1 gap-3">
        <DetailPanel
          ouvert={detail != null}
          onFermer={onFermerDetail}
          titre={detail?.titre ?? ""}
          sousTitre={detail?.sousTitre}
        >
          {detail?.description && <Markdown>{detail.description}</Markdown>}
          {detail?.contenu}
        </DetailPanel>

        <Card
          className="min-h-0 min-w-0 flex-1"
          classeContenu="flex h-full min-h-0 flex-col gap-3 p-4"
        >
          {plusieursVues && (
            <Tabs
              value={vueCourante!.code}
              onValueChange={onChangerVue}
              className="shrink-0"
            >
              <TabsList aria-label="Visualisations">
                {vues!.map((v) => (
                  <TabsTrigger key={v.code} value={v.code}>
                    {v.libelle}
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>
          )}
          {/* Un diagramme plus grand que la carte se parcourt avec une barre
              VISIBLE (`defilant`, posé par `Zoomable`), et se zoome. */}
          <Zoomable plein className="min-h-0 flex-1">
            {vueCourante ? vueCourante.contenu : children}
          </Zoomable>
        </Card>
      </div>
    </div>
  );

  return canal ? (
    <FournisseurDetail value={canal}>{corps}</FournisseurDetail>
  ) : (
    corps
  );
}

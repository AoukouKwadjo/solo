import { Layers } from "lucide-react";

import { useIdeationStore } from "../../../stores/ideation";

/** La pastille « idéation courante » qui ouvre `ModalIdeation`. Une seule
 *  version, partagée par l'onglet Idéation et par Persona › Analyses : le choix
 *  vit dans le store, donc choisir une idéation dans l'un la choisit dans
 *  l'autre. */
export function BadgeIdeation({
  projetId,
  sousChoix,
}: {
  projetId: number;
  /** Mobile : le choix le plus précis fait dans la modale (diagramme, thème).
   *  Il s'affiche À LA PLACE de l'idéation — le bouton dit ce qu'on regarde. */
  sousChoix?: string | null;
}) {
  const courante = useIdeationStore((s) => s.courante[projetId] ?? "");
  const ouvrirModal = useIdeationStore((s) => s.ouvrirModal);
  return (
    <button
      type="button"
      onClick={() => ouvrirModal(projetId)}
      // `max-w-52` + `truncate` : un long nom d'idéation ne pousse pas le reste
      // de l'en-tête hors de l'écran.
      className="flex max-w-52 min-w-0 items-center gap-1.5 rounded-full border border-bord bg-surface2 px-3 py-1 text-xs text-fg transition hover:border-fg/40"
      title="Choisir l'idéation"
    >
      <Layers className="h-3.5 w-3.5 shrink-0 text-amber-500" />
      {sousChoix ? (
        <span className="truncate font-semibold">{sousChoix}</span>
      ) : courante ? (
        <span className="truncate font-semibold">{courante}</span>
      ) : (
        <span className="text-muted">Toutes idéations</span>
      )}
    </button>
  );
}

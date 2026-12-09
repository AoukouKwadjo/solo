import type { MouseEvent as ReactMouseEvent } from "react";
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Clock, Radar, Tag as TagIcon } from "lucide-react";

import type { ProjetAvecTags } from "../../types";
import { usePositionEcran } from "../../lib/position-ecran";
import { ETAT_BADGE, ETAT_LABEL, couleurIcone, glypheType } from "./projet-ui";
import { PresencesProjet } from "./PresencesProjet";

interface Props {
  projet: ProjetAvecTags;
  onOuvrir: (projet: ProjetAvecTags) => void;
  onMenu?: (projet: ProjetAvecTags, e: ReactMouseEvent) => void;
  /** Bascule d'appartenance à la sélection (Ctrl/⌘ + clic). */
  onSelect?: (projet: ProjetAvecTags, e: ReactMouseEvent) => void;
  /** Cette tuile fait-elle partie de la sélection multiple courante ? */
  selectionne?: boolean;
}

/** Ancienneté lisible (« aujourd'hui », « il y a 3 j »…) — même logique que la fiche. */
function relatif(iso: string): string {
  const j = Math.floor((Date.now() - new Date(iso).getTime()) / 86_400_000);
  if (j < 1) return "aujourd'hui";
  if (j < 30) return `il y a ${j} j`;
  const m = Math.floor(j / 30);
  if (m < 12) return `il y a ${m} mois`;
  return `il y a ${Math.floor(m / 12)} an(s)`;
}

/** Une icône de projet sur le bureau, façon raccourci d'application.
 *  Survol immobile 2 s → mini-description près du curseur. */
export function ProjectTile({
  projet,
  onOuvrir,
  onMenu,
  onSelect,
  selectionne,
}: Props) {
  const [tip, setTip] = useState<{ x: number; y: number } | null>(null);
  const timer = useRef<number | undefined>(undefined);

  const annuler = () => {
    if (timer.current) window.clearTimeout(timer.current);
    setTip(null);
  };

  const planifier = (e: ReactMouseEvent) => {
    // tout mouvement annule et relance le compte à rebours de 2 s
    setTip(null);
    if (timer.current) window.clearTimeout(timer.current);
    const x = e.clientX;
    const y = e.clientY;
    timer.current = window.setTimeout(() => setTip({ x: x + 16, y: y + 16 }), 2000);
  };

  useEffect(() => () => annuler(), []);

  return (
    <button
      type="button"
      onDoubleClick={(e) => {
        if (e.ctrlKey || e.metaKey) return; // le double-clic Ctrl reste une (dé)sélection
        onOuvrir(projet);
      }}
      onClick={(e) => {
        annuler();
        // Ctrl/⌘ + clic → (dé)sélection multiple, sans ouvrir la fiche.
        // stopPropagation : sinon le clic remonte au bureau qui vide la sélection.
        if (e.ctrlKey || e.metaKey) {
          e.preventDefault();
          e.stopPropagation();
          onSelect?.(projet, e);
          return;
        }
        if (e.detail === 0) onOuvrir(projet);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        annuler();
        onMenu?.(projet, e);
      }}
      onMouseMove={planifier}
      onMouseLeave={annuler}
      className={`group flex justify-center w-32 flex-col items-center gap-2 rounded-lg p-3 text-center transition focus:outline-none ${
        selectionne
          ? "bg-sky-400/20 ring-2 ring-sky-400/80"
          : "hover:bg-fg/5 focus:bg-fg/10"
      }`}
    >
      {projet.image ? (
        <img
          src={projet.image}
          alt={projet.nom}
          className="max-h-24 max-w-24 rounded-2xl object-cover transition group-hover:scale-105"
        />
      ) : (
        <div
          className={`flex h-24 w-24 items-center justify-center rounded-2xl bg-linear-to-br ${couleurIcone(
            projet.type,
          )} text-2xl font-semibold text-white shadow-lg transition group-hover:scale-105`}
        >
          {glypheType(projet.type)}
        </div>
      )}
      <span
        className={`inline-flex max-w-full items-center gap-1.5 rounded-full px-2 py-0.5 text-[12px] ${ETAT_BADGE[projet.etat]}`}
      >
        <span className="truncate">{projet.nom}</span>
        <PresencesProjet projet={projet} sansCouleur />
      </span>

      {tip &&
        createPortal(
          <TooltipProjet x={tip.x} y={tip.y}>
            {/* En-tête : icône du projet + nom + état — reprend l'identité de la fiche. */}
            <div className="flex flex-col items-center gap-2">
              {projet.image ? (
                <img
                  src={projet.image}
                  alt=""
                  className="h-22 shrink-0 object-cover"
                />
              ) : (
                <span
                  className={`flex h-22 shrink-0 items-center justify-center bg-linear-to-br ${couleurIcone(
                    projet.type,
                  )} text-sm font-semibold text-white`}
                >
                  {glypheType(projet.type)}
                </span>
              )}
              <div className="min-w-0 flex items-center gap-2 mt-2">
                <span className="block truncate font-semibold text-fg">
                  {projet.nom}
                </span>
                <span
                  className={`inline-block px-1.5 py-0.5 text-[11px] ${ETAT_BADGE[projet.etat]}`}
                >
                  {ETAT_LABEL[projet.etat]}
                </span>
              </div>
            </div>

            <p className="mt-2 leading-relaxed text-muted">
              {projet.description || "Aucune description."}
            </p>

            {/* Détails façon en-tête de fiche : créé · détection · type/tags. */}
            <div className="mt-2 space-y-1 border-t border-bord pt-2 text-muted">
              <span className="flex items-center gap-1.5">
                <Clock className="h-3.5 w-3.5 shrink-0" />
                Créé {relatif(projet.cree_le)}
              </span>
              <span className="flex items-center gap-1.5">
                <Radar className="h-3.5 w-3.5 shrink-0" />
                Détection : {projet.source_detection}
              </span>
              {(projet.type || projet.tags.length > 0) && (
                <span className="flex items-center gap-1.5">
                  <TagIcon className="h-3.5 w-3.5 shrink-0" />
                  {[projet.type, ...projet.tags.map((t) => t.libelle)]
                    .filter(Boolean)
                    .join(" / ")}
                </span>
              )}
            </div>
          </TooltipProjet>,
          document.body,
        )}
    </button>
  );
}

/** Conteneur du tooltip : positionné en `fixed` à `(x, y)` mais recadré dans la
 *  fenêtre pour ne jamais déborder (près des bords bas/droit du bureau). */
function TooltipProjet({
  x,
  y,
  children,
}: {
  x: number;
  y: number;
  children: React.ReactNode;
}) {
  const { ref, style } = usePositionEcran(x, y, { flip: false });
  return (
    <div
      ref={ref}
      className="pointer-events-none fixed z-160 w-64 border border-bord bg-surface p-3 text-left text-xs shadow-xl"
      style={style}
    >
      {children}
    </div>
  );
}

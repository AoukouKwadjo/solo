import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { ChevronRight } from "lucide-react";

import { usePositionEcran } from "../lib/position-ecran";

export interface MenuItem {
  label: string;
  /** Action au clic. Absente/ignorée si l'item n'a que des `enfants` (sous-menu). */
  onClick?: () => void;
  danger?: boolean;
  separateurAvant?: boolean;
  /** Icône optionnelle affichée avant le libellé. */
  icone?: ReactNode;
  /** Sous-menu (flyout) — évite les listes plates trop longues. */
  enfants?: MenuItem[];
}

interface Props {
  x: number;
  y: number;
  items: MenuItem[];
  onFermer: () => void;
}

/** Menu contextuel générique, rendu en portail (au-dessus des fenêtres). Gère les
 *  sous-menus en cascade (flyout au survol) pour ne pas allonger le menu racine.
 *  Les écouteurs de fermeture sont différés pour ne pas se refermer à l'ouverture. */
export function ContextMenu({ x, y, items, onFermer }: Props) {
  // Repositionne le menu pour qu'il reste dans la fenêtre (flip si débordement).
  const { ref, style } = usePositionEcran(x, y);

  useEffect(() => {
    // Fermeture au clic/clic droit DEHORS : on écoute en phase CAPTURE sur le
    // document et on teste `ref.contains`. Plus robuste que de dépendre de la
    // propagation (une zone qui `stopPropagation` n'empêche plus la fermeture).
    // `mousedown` (et non `click`) pour fermer dès l'appui, sans attendre le relâché.
    const dehors = (e: Event) => {
      const el = ref.current;
      if (el && e.target instanceof Node && !el.contains(e.target)) onFermer();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onFermer();
    };
    // Différé (0 ms) : ne pas capter le mousedown/contextmenu qui vient d'ouvrir le menu.
    const t = window.setTimeout(() => {
      document.addEventListener("mousedown", dehors, true);
      document.addEventListener("contextmenu", dehors, true);
    }, 0);
    window.addEventListener("keydown", onKey);
    return () => {
      window.clearTimeout(t);
      document.removeEventListener("mousedown", dehors, true);
      document.removeEventListener("contextmenu", dehors, true);
      window.removeEventListener("keydown", onKey);
    };
  }, [onFermer, ref]);

  return createPortal(
    <div
      ref={ref}
      className="fixed z-200"
      style={style}
      onContextMenu={(e) => e.preventDefault()}
    >
      <MenuListe items={items} onFermer={onFermer} />
    </div>,
    document.body,
  );
}

/** Un panneau de menu (racine ou sous-menu) : liste d'items, flyout au survol.
 *  `versGauche` propage le sens d'ouverture des flyouts une fois qu'on a dû se
 *  retourner (évite qu'un sous-sous-menu ne reparte à droite hors écran). */
function MenuListe({
  items,
  onFermer,
  versGauche = false,
}: {
  items: MenuItem[];
  onFermer: () => void;
  versGauche?: boolean;
}) {
  const [ouvert, setOuvert] = useState<number | null>(null);

  return (
    // overflow-visible obligatoire : un `overflow-y` non-visible forcerait aussi
    // `overflow-x` à `auto` (règle CSS), ce qui rognerait le sous-menu en `left-full`.
    <div className="min-w-52 overflow-visible border border-bord bg-surface py-1 text-sm shadow-2xl backdrop-blur-md">
      {items.map((item, i) => {
        const aEnfants = !!item.enfants?.length;
        return (
          <div
            key={item.label}
            className="relative"
            onMouseEnter={() => aEnfants && setOuvert(i)}
            onMouseLeave={() => aEnfants && setOuvert((o) => (o === i ? null : o))}
          >
            {item.separateurAvant && <div className="my-1 h-px bg-fg/10" />}
            <button
              type="button"
              onClick={() => {
                if (aEnfants) {
                  setOuvert((o) => (o === i ? null : i));
                  return;
                }
                item.onClick?.();
                onFermer();
              }}
              className={`flex w-full items-center gap-2 px-3 py-1.5 text-left transition hover:bg-fg/10 ${
                item.danger ? "text-rose-500" : "text-fg"
              }`}
            >
              {item.icone}
              <span className="truncate">{item.label}</span>
              {aEnfants && (
                <ChevronRight className="ml-auto h-3.5 w-3.5 shrink-0 text-muted" />
              )}
            </button>

            {aEnfants && ouvert === i && item.enfants && (
              <Flyout
                items={item.enfants}
                onFermer={onFermer}
                versGaucheParent={versGauche}
              />
            )}
          </div>
        );
      })}
    </div>
  );
}

/** Sous-menu (flyout) : s'ouvre à droite par défaut, mais bascule à GAUCHE s'il
 *  déborderait de la fenêtre (ou si le parent s'ouvrait déjà vers la gauche). */
function Flyout({
  items,
  onFermer,
  versGaucheParent,
}: {
  items: MenuItem[];
  onFermer: () => void;
  versGaucheParent: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [gauche, setGauche] = useState(versGaucheParent);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    // Si le flyout (ouvert à droite) dépasse le bord droit → ouvrir à gauche.
    if (!versGaucheParent && r.right > window.innerWidth - 4) setGauche(true);
    else setGauche(versGaucheParent);
  }, [versGaucheParent]);

  return (
    <div
      ref={ref}
      className={`absolute top-0 z-10 ${gauche ? "right-full mr-0.5" : "left-full ml-0.5"}`}
    >
      <MenuListe items={items} onFermer={onFermer} versGauche={gauche} />
    </div>
  );
}

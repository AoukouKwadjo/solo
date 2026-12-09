import { useLayoutEffect, useRef, useState } from "react";

interface Options {
  /** Marge minimale au bord de la fenêtre (px). */
  marge?: number;
  /** Décalage appliqué quand on retourne (flip) plutôt que translater. Sinon on
   *  clampe simplement dans la fenêtre. */
  flip?: boolean;
}

/** Positionne un élément flottant (menu contextuel, tooltip) rendu en `fixed` à
 *  `(x, y)` en le gardant DANS la fenêtre. Mesure l'élément après montage et
 *  ajuste `left`/`top` : si l'élément déborde à droite/bas, on le retourne par
 *  rapport au point d'ancrage (flip) ou on le recale au bord.
 *
 *  Retourne `{ ref, style }` à appliquer sur l'élément flottant. */
export function usePositionEcran(
  x: number,
  y: number,
  { marge = 8, flip = true }: Options = {},
) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number }>({
    left: x,
    top: y,
  });

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const { width: w, height: h } = el.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    let left = x;
    let top = y;

    // Horizontal : déborde à droite → flip à gauche du point, ou recale au bord.
    if (x + w + marge > vw) {
      left = flip ? Math.max(marge, x - w) : Math.max(marge, vw - w - marge);
    }
    // Vertical : déborde en bas → flip au-dessus du point, ou recale au bord.
    if (y + h + marge > vh) {
      top = flip ? Math.max(marge, y - h) : Math.max(marge, vh - h - marge);
    }
    // Garde-fou : jamais sous la marge haute/gauche.
    left = Math.max(marge, left);
    top = Math.max(marge, top);

    setPos({ left, top });
  }, [x, y, marge, flip]);

  return { ref, style: { left: pos.left, top: pos.top } as const };
}

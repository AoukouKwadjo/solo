import { useRef, useState, type CSSProperties, type PointerEvent } from "react";

// Une feuille du bas se ferme en la tirant vers le bas, comme partout sur un
// téléphone : par sa poignée et son en-tête (le corps garde son défilement).
// Relâchée tôt, elle revient en place ; tirée loin, ou d'un geste vif, elle se
// ferme. Un bouton de l'en-tête reste un bouton : le geste n'y commence pas.

const DISTANCE = 120;
const VITESSE = 0.5; // px/ms
const DISTANCE_GESTE_VIF = 30;

export interface Glisser {
  /** À poser sur la poignée et l'en-tête. */
  poignee: {
    onPointerDown: (e: PointerEvent<HTMLElement>) => void;
    onPointerMove: (e: PointerEvent<HTMLElement>) => void;
    onPointerUp: (e: PointerEvent<HTMLElement>) => void;
    onPointerCancel: () => void;
    style: CSSProperties;
  };
  /** Le style de la feuille : elle suit le doigt. */
  style: CSSProperties | undefined;
}

export function useGlisserPourFermer(onFermer: () => void, actif = true): Glisser {
  const [decalage, setDecalage] = useState(0);
  const depart = useRef<{ y: number; t: number } | null>(null);

  const finir = () => {
    depart.current = null;
    setDecalage(0);
  };

  return {
    poignee: {
      onPointerDown: (e) => {
        if (!actif || (e.pointerType === "mouse" && e.button !== 0)) return;
        if ((e.target as HTMLElement).closest("button, a, input, select, textarea")) return;
        depart.current = { y: e.clientY, t: e.timeStamp };
        e.currentTarget.setPointerCapture(e.pointerId);
      },
      onPointerMove: (e) => {
        if (!depart.current) return;
        setDecalage(Math.max(0, e.clientY - depart.current.y));
      },
      onPointerUp: (e) => {
        const d = depart.current;
        if (!d) return;
        const distance = e.clientY - d.y;
        const vitesse = distance / Math.max(1, e.timeStamp - d.t);
        finir();
        if (distance > DISTANCE || (distance > DISTANCE_GESTE_VIF && vitesse > VITESSE)) onFermer();
      },
      onPointerCancel: finir,
      // Sans lui, le navigateur prendrait le geste pour un défilement.
      style: actif ? { touchAction: "none" } : {},
    },
    style: !actif
      ? undefined
      : decalage > 0
        ? { transform: `translateY(${decalage}px)`, transition: "none" }
        : { transition: "transform 150ms ease-out" },
  };
}

import mermaid from "mermaid";
import { useEffect, useRef, useState } from "react";

import { useUiStore } from "../../../stores/ui";
import { TuileErreur } from "../../../components/TuileErreur";

let prochainId = 0;

/** Dénude une éventuelle fence markdown (```mermaid … ```) : Claude l'écrit
 *  parfois par réflexe alors que le corps du bloc `:::` EST déjà le conteneur.
 *  Mermaid échoue si on lui passe les backticks → on les retire. */
function texteMermaid(corps: string): string {
  const t = corps.trim();
  const fence = t.match(/^```(?:mermaid)?\s*\n([\s\S]*?)\n```$/i);
  return (fence ? fence[1] : t).trim();
}

/** Diagramme Mermaid : le corps du bloc EST le texte mermaid (flux, gitGraph,
 *  séquence…). Rendu déterministe, aucune IA. Le thème suit clair/sombre. */
export function Diagramme({ corps }: { corps: string }) {
  const theme = useUiStore((s) => s.theme);
  const ref = useRef<HTMLDivElement>(null);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    let annule = false;
    const id = `mermaid-${prochainId++}`;
    mermaid.initialize({
      startOnLoad: false,
      theme: theme === "sombre" ? "dark" : "default",
      securityLevel: "strict",
      // Sans lui, un texte invalide fait dessiner par Mermaid son image
      // d'erreur (une bombe) au bas de la page, hors du composant, et elle y
      // reste — une par diagramme raté, tapé à moitié dans l'éditeur compris.
      // L'erreur est déjà dite ici, à la place du diagramme.
      suppressErrorRendering: true,
      // Liens DROITS (segments) plutôt que courbes de Bézier → plus lisible,
      // surtout pour les diagrammes d'architecture (onglet Technologie).
      flowchart: { curve: "linear" },
    });
    mermaid
      .render(id, texteMermaid(corps))
      .then(({ svg }) => {
        if (annule || !ref.current) return;
        ref.current.innerHTML = svg;
        setErreur(null);
      })
      .catch((e: unknown) => {
        if (!annule) setErreur(String(e));
      });
    return () => {
      annule = true;
    };
  }, [corps, theme]);

  if (erreur) {
    return <TuileErreur erreur={erreur} titre="Diagramme invalide" compacte />;
  }

  return (
    <div
      ref={ref}
      className="flex justify-center overflow-auto rounded-lg border border-bord bg-surface2 p-3"
    />
  );
}

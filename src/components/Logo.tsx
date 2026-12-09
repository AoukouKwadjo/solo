import { useState } from "react";
import { Boxes } from "lucide-react";

import { cheminsLogo } from "../lib/logos";

interface Props {
  /** Nom de la techno (`React`, `laravel`…) ou chemin explicite (`/x.png`). */
  nom: string | undefined | null;
  /** Taille en px (carré). */
  taille?: number;
  /** Couleur de fond de l'icône de repli. */
  couleur?: string;
  /** Texte alternatif / info-bulle. */
  alt?: string;
  className?: string;
}

/** Logo d'une techno résolu depuis son nom : tente `/<nom>.png`, `.svg`, `.jpg`…
 *  dans `public/` (via `onError` en cascade) et, si aucun ne charge, affiche une
 *  icône de repli. Déposer le logo dans `public/` suffit — aucun registre. */
export function Logo({ nom, taille = 36, couleur = "#6366f1", alt, className }: Props) {
  const candidats = cheminsLogo(nom);
  const [i, setI] = useState(0);

  const src = candidats[i];
  if (!src) {
    return (
      <span
        className={`flex shrink-0 items-center justify-center rounded text-white ${className ?? ""}`}
        style={{ width: taille, height: taille, background: couleur }}
        title={alt ?? (nom || undefined) ?? undefined}
      >
        <Boxes style={{ width: taille * 0.56, height: taille * 0.56 }} />
      </span>
    );
  }

  return (
    <img
      src={src}
      alt={alt ?? nom ?? ""}
      title={alt ?? (nom || undefined) ?? undefined}
      width={taille}
      height={taille}
      className={`shrink-0 rounded object-contain ${className ?? ""}`}
      // Chemin suivant si celui-ci échoue ; le dernier échec → `src` vide → repli.
      onError={() => setI((n) => n + 1)}
    />
  );
}

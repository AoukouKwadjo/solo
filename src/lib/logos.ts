// Résolution des logos de technologies : Claude écrit un NOM simple (`react`,
// `laravel`…) et Solo tente de charger l'image correspondante dans `public/`.
// PAS de registre statique à maintenir : on essaie plusieurs chemins candidats
// (`/react.png`, `/react.svg`…) et le composant <Logo> bascule sur une icône de
// repli via `onError` si aucun ne charge (pattern React classique). Déposer un
// logo dans `public/` suffit pour qu'il apparaisse.

/** Normalise un nom en base de fichier candidate : minuscules, sans extension,
 *  espaces → rien (`Postgresql.png` → `postgresql`, `React` → `react`). */
function baseNom(v: string): string {
  return v
    .trim()
    .toLowerCase()
    .replace(/\.[a-z0-9]+$/, "")
    .replace(/\s+/g, "");
}

// Extensions tentées, dans l'ordre (les plus courantes d'abord).
const EXTS = ["png", "svg", "jpg", "jpeg", "webp"];

/** Chemins d'image candidats pour un nom/techno. Un chemin déjà explicite
 *  (`/x.png`, URL http) est renvoyé tel quel (rétro-compat). Sinon on propose
 *  `/<nom>.<ext>` pour chaque extension → le composant les essaie en cascade. */
export function cheminsLogo(nom: string | undefined | null): string[] {
  if (!nom) return [];
  if (/^https?:\/\//.test(nom) || nom.startsWith("/")) return [nom];
  const base = baseNom(nom);
  if (!base) return [];
  return EXTS.map((ext) => `/${base}.${ext}`);
}

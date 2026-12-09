// Modifier une section de la fiche, c'est modifier **la source** des blocs
// qu'elle montre (`.solo/fiche.md`) : la personne voit le code de la
// connaissance, le change, et le fichier est réécrit autour — le reste du
// fichier ne bouge pas d'un caractère. Pur.

import { trouverBlocs } from "../documents/editeur/blocs";

/** Ce qu'une section montre : des types de blocs, ou l'en-tête (front-matter
 *  et titre), ou le fichier entier. */
export type Portee = { types: string[] } | "entete" | "tout";

export interface Extrait {
  /** La source montrée à la personne. */
  source: string;
  /** Les morceaux du fichier qu'elle remplace, dans l'ordre. */
  morceaux: { de: number; a: number }[];
}

const FRONT = /^---\n[\s\S]*?\n---\n?/;
const lf = (s: string) => s.replace(/\r\n/g, "\n");

/** La source qu'une section montre, ou `null` si le fichier n'en a pas (la
 *  section vient alors d'une fiche en prose : on modifie le fichier entier). */
export function extraire(texte: string, portee: Portee): Extrait | null {
  const t = lf(texte);
  if (portee === "tout") return { source: t, morceaux: [{ de: 0, a: t.length }] };
  const morceaux: { de: number; a: number }[] = [];
  let types: string[];
  if (portee === "entete") {
    const f = FRONT.exec(t);
    if (f) morceaux.push({ de: 0, a: f[0].replace(/\n$/, "").length });
    types = ["titre"];
  } else {
    types = portee.types;
  }
  for (const b of trouverBlocs(t)) if (types.includes(b.type)) morceaux.push({ de: b.de, a: b.a });
  if (morceaux.length === 0) return null;
  return { source: morceaux.map((m) => t.slice(m.de, m.a)).join("\n\n"), morceaux };
}

/** Le fichier avec ces morceaux remplacés par `nouveau` : le texte prend la
 *  place du premier, les suivants disparaissent. Ce qui se trouvait entre eux
 *  (un autre bloc) reste, à sa place. */
export function remplacer(texte: string, extrait: Extrait, nouveau: string): string {
  const t = lf(texte);
  const [premier, ...suivants] = extrait.morceaux;
  let sortie = t.slice(0, premier.de) + lf(nouveau).trimEnd();
  let pos = premier.a;
  for (const m of suivants) {
    const entre = t.slice(pos, m.de);
    // Rien qu'un blanc entre deux morceaux : il appartenait à la source montrée.
    if (entre.trim()) sortie += entre.replace(/\n+$/, "");
    pos = m.a;
  }
  return sortie + t.slice(pos);
}

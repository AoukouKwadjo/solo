// Plugin remark : `[[code|libellé]]` devient un lien `#mention:code` dans
// l'arbre markdown, que `Markdown.tsx` rend avec `<Mention>`. Travailler sur
// l'arbre (et non sur le texte brut) laisse intacts les blocs de code et le
// code en ligne : ce sont d'autres nœuds, jamais visités.

import { MOTIF_MENTION, PREFIXE_LIEN } from "./mentions";

interface Noeud {
  type: string;
  value?: string;
  url?: string;
  children?: Noeud[];
}

function decouper(valeur: string): Noeud[] {
  const out: Noeud[] = [];
  let dernier = 0;
  for (const m of valeur.matchAll(MOTIF_MENTION)) {
    const debut = m.index ?? 0;
    if (debut > dernier) out.push({ type: "text", value: valeur.slice(dernier, debut) });
    const code = m[1].trim();
    out.push({
      type: "link",
      url: PREFIXE_LIEN + encodeURIComponent(code),
      children: [{ type: "text", value: m[2]?.trim() || code }],
    });
    dernier = debut + m[0].length;
  }
  if (dernier < valeur.length) out.push({ type: "text", value: valeur.slice(dernier) });
  return out;
}

function parcourir(n: Noeud): void {
  if (!n.children) return;
  const enfants: Noeud[] = [];
  for (const c of n.children) {
    if (c.type === "text" && c.value?.includes("[[")) {
      enfants.push(...decouper(c.value));
    } else {
      // Pas de mention dans un lien : un lien dans un lien n'existe pas.
      if (c.type !== "link" && c.type !== "linkReference") parcourir(c);
      enfants.push(c);
    }
  }
  n.children = enfants;
}

export function remarqueMentions() {
  return (arbre: Noeud) => {
    parcourir(arbre);
  };
}

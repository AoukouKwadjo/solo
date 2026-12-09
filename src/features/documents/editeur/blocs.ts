// Repérage des blocs `:::` d'un texte, ligne à ligne — la même règle que le
// parseur du cœur (`connaissance.rs` : `::: <type>` ouvre, `:::` seul ferme, en
// début de ligne). Ne sert qu'à savoir **où** est un bloc dans l'éditeur ; ce
// qu'il contient, c'est le cœur qui le dit (`analyser_connaissance`).
//
// Pur, sans CodeMirror : testable et réutilisable.

export interface BlocRepere {
  /** Position du premier caractère de la ligne d'ouverture. */
  de: number;
  /** Position de la fin de la ligne de fermeture. */
  a: number;
  type: string;
  texte: string;
}

const OUVERTURE = /^\s*:::\s*([a-z0-9_-]+)\s*$/;
const FERMETURE = /^\s*:::\s*$/;

/** Les blocs de premier niveau, dans l'ordre. Un bloc jamais fermé n'est pas
 *  un bloc : il reste du texte, que l'éditeur montre tel quel. Les clôtures de
 *  code (```) sont respectées : un `:::` dedans est littéral. */
export function trouverBlocs(texte: string): BlocRepere[] {
  const blocs: BlocRepere[] = [];
  let pos = 0;
  let profondeur = 0;
  let debut = 0;
  let type = "";
  let dansCode = false;
  for (const ligne of texte.split("\n")) {
    const fin = pos + ligne.length;
    if (/^\s*```/.test(ligne)) {
      dansCode = !dansCode;
    } else if (!dansCode) {
      const o = OUVERTURE.exec(ligne);
      if (o) {
        if (profondeur === 0) {
          debut = pos;
          type = o[1];
        }
        profondeur += 1;
      } else if (FERMETURE.test(ligne) && profondeur > 0) {
        profondeur -= 1;
        if (profondeur === 0) blocs.push({ de: debut, a: fin, type, texte: texte.slice(debut, fin) });
      }
    }
    pos = fin + 1;
  }
  return blocs;
}

/** Une valeur YAML sûre : une chaîne JSON est aussi une chaîne YAML. */
const yaml = (s: string) => JSON.stringify(s);

/** Le composant construit **depuis la sélection** : elle en devient le
 *  contenu, au lieu d'être remplacée par le gabarit. Un tableau prend ses
 *  lignes (cellules séparées par une tabulation, `|`, `;` ou une virgule ; la
 *  première ligne en en-tête), une carte sa première ligne pour titre. */
export function composantDepuis(type: string, selection: string): string | null {
  const texte = selection.trim();
  if (!texte) return null;
  switch (type) {
    case "decision":
    case "diagramme":
    case "titre":
      return `::: ${type}\n${texte}\n:::`;
    case "carte": {
      const [titre, ...reste] = texte.split("\n");
      const description = reste.join(" ").trim();
      return `::: carte\n---\ntitre: ${yaml(titre.trim())}\n${description ? `description: ${yaml(description)}\n` : ""}---\n:::`;
    }
    case "tableau": {
      const lignes = texte
        .split("\n")
        .map((l) => l.trim().replace(/^\||\|$/g, ""))
        .filter((l) => l && !/^[\s|:-]+$/.test(l))
        .map((l) => {
          const sep = l.includes("\t") ? "\t" : l.includes("|") ? "|" : l.includes(";") ? ";" : ",";
          return l.split(sep).map((c) => c.trim());
        });
      if (lignes.length === 0) return null;
      const [entetes, ...corps] = lignes;
      const flux = (c: string[]) => `[${c.map(yaml).join(", ")}]`;
      const rangs = corps.length ? corps.map((c) => `  - ${flux(c)}`).join("\n") : `  - ${flux(entetes.map(() => ""))}`;
      return `::: tableau\n---\nentetes: ${flux(entetes)}\nlignes:\n${rangs}\n---\n:::`;
    }
    default:
      return null;
  }
}

/** Les composants de Solo qu'on peut insérer, avec un gabarit qui se rend du
 *  premier coup. */
export const COMPOSANTS: { type: string; libelle: string; gabarit: string }[] = [
  {
    type: "decision",
    libelle: "Décision",
    gabarit: "::: decision\n**Décidé** : …\n\n**Pourquoi** : …\n:::",
  },
  {
    type: "tableau",
    libelle: "Tableau",
    gabarit: "::: tableau\n---\nentetes: [Élément, État]\nlignes:\n  - [Premier, à faire]\n  - [Second, fait]\n---\n:::",
  },
  {
    type: "diagramme",
    libelle: "Diagramme",
    gabarit: "::: diagramme\nflowchart LR\n  A[Début] --> B[Suite]\n:::",
  },
  {
    type: "carte",
    libelle: "Carte",
    gabarit: '::: carte\n---\ntitre: "À retenir"\nicone: "💡"\ndescription: "…"\n---\n:::',
  },
  {
    type: "titre",
    libelle: "Titre de section",
    gabarit: "::: titre\nNouvelle section\n:::",
  },
];

// ── Identifiants : désigner un bloc à la voix, où que soit le curseur ────────
//
// Chaque composant reçoit à sa création un `code` (la clé d'identité de la
// syntaxe `.solo/`) : `stx1` est le premier tableau, `sdx2` la deuxième
// décision. Il se modifie à la main comme toute propriété ; on ne fait que
// proposer le premier libre. « rangée a, b dans stx1 » vise alors ce tableau-là.

/** Le préfixe d'un type : `s` (Solo) + une lettre du type + `x`. */
const PREFIXES: Record<string, string> = {
  tableau: "stx",
  decision: "sdx",
  diagramme: "sgx",
  carte: "scx",
  titre: "shx",
};

export const prefixeDe = (type: string): string => PREFIXES[type] ?? `s${type.charAt(0) || "b"}x`;

/** Les lignes `[de, a)` des propriétés d'un bloc — entre les `---` qui suivent
 *  immédiatement la ligne d'ouverture. */
function zoneProps(lignes: string[]): { de: number; a: number } | null {
  if (lignes[1]?.trim() !== "---") return null;
  for (let i = 2; i < lignes.length - 1; i++) if (lignes[i].trim() === "---") return { de: 2, a: i };
  return null;
}

/** Le `code` d'un bloc, s'il en a un. */
export function codeDuBloc(texte: string): string | null {
  const lignes = texte.split("\n");
  const z = zoneProps(lignes);
  if (!z) return null;
  for (let i = z.de; i < z.a; i++) {
    const m = /^code:\s*["']?([^"'\s]+)["']?\s*$/.exec(lignes[i]);
    if (m) return m[1];
  }
  return null;
}

/** Les codes déjà portés par les blocs d'un texte. */
export function codesDuTexte(texte: string): Set<string> {
  const codes = new Set<string>();
  for (const b of trouverBlocs(texte)) {
    const c = codeDuBloc(b.texte);
    if (c) codes.add(c.toLowerCase());
  }
  return codes;
}

/** Le premier code libre pour ce type, dans tous les textes donnés. */
export function prochainCode(type: string, ...textes: string[]): string {
  const pris = new Set(textes.flatMap((t) => [...codesDuTexte(t)]));
  const p = prefixeDe(type);
  for (let n = 1; ; n++) if (!pris.has(`${p}${n}`)) return `${p}${n}`;
}

/** Le bloc, avec ce code en première propriété (inchangé s'il en a déjà un). */
export function avecCode(bloc: string, code: string): string {
  if (codeDuBloc(bloc)) return bloc;
  const lignes = bloc.split("\n");
  if (zoneProps(lignes)) lignes.splice(2, 0, `code: ${code}`);
  else lignes.splice(1, 0, "---", `code: ${code}`, "---");
  return lignes.join("\n");
}

/** Le bloc dont le code termine ces mots (« le tableau stx1 » vise `stx1`). */
export function blocParCode(doc: string, id: string): BlocRepere | null {
  if (!id) return null;
  let meilleur: { bloc: BlocRepere; longueur: number } | null = null;
  for (const b of trouverBlocs(doc)) {
    const c = codeDuBloc(b.texte)?.toLowerCase();
    if (c && id.endsWith(c) && (!meilleur || c.length > meilleur.longueur)) meilleur = { bloc: b, longueur: c.length };
  }
  return meilleur?.bloc ?? null;
}

/** Un changement du document, en positions du texte d'origine. */
export interface Modif {
  from: number;
  to: number;
  insert: string;
}

const remplacer = (bloc: BlocRepere, lignes: string[]): Modif => ({ from: bloc.de, to: bloc.a, insert: lignes.join("\n") });

/** Une ligne de plus à un `::: tableau` (dans `lignes:` de ses propriétés). */
export function ajouterRangee(bloc: BlocRepere, cellules: string[]): Modif | null {
  if (bloc.type !== "tableau" || cellules.length === 0) return null;
  const lignes = bloc.texte.split("\n");
  const z = zoneProps(lignes);
  if (!z) return null;
  const rang = `  - [${cellules.map(yaml).join(", ")}]`;
  const i = lignes.slice(z.de, z.a).findIndex((l) => /^lignes:/.test(l)) + z.de;
  if (i < z.de) {
    lignes.splice(z.a, 0, "lignes:", rang);
  } else if (/^lignes:\s*\[\s*\]\s*$/.test(lignes[i])) {
    lignes.splice(i, 1, "lignes:", rang);
  } else if (/^lignes:\s*$/.test(lignes[i])) {
    let j = i + 1;
    while (j < z.a && /^\s*-/.test(lignes[j])) j++;
    lignes.splice(j, 0, rang);
  } else {
    // `lignes: [[…]]` écrit à la main, en une ligne : on n'y touche pas.
    return null;
  }
  return remplacer(bloc, lignes);
}

/** Une ligne de texte à la fin du corps du bloc. */
export function ajouterAuCorps(bloc: BlocRepere, texte: string): Modif {
  const lignes = bloc.texte.split("\n");
  lignes.splice(lignes.length - 1, 0, texte);
  return remplacer(bloc, lignes);
}

/** Le corps du bloc remplacé (ses propriétés gardées). Un tableau n'a pas de
 *  corps à remplacer. */
export function remplacerCorps(bloc: BlocRepere, texte: string): Modif | null {
  if (bloc.type === "tableau" || bloc.type === "carte") return null;
  const lignes = bloc.texte.split("\n");
  const z = zoneProps(lignes);
  const debut = z ? z.a + 1 : 1;
  return remplacer(bloc, [...lignes.slice(0, debut), texte, lignes[lignes.length - 1]]);
}

/** Le bloc retiré, avec son retour à la ligne. */
export function supprimerBloc(doc: string, bloc: BlocRepere): Modif {
  return { from: bloc.de, to: Math.min(bloc.a + 1, doc.length), insert: "" };
}

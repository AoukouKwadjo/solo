import type {
  ModeleCasUtilisation,
  ModeleMcd,
  ModeleMct,
  ModeleSequence,
  Modele,
} from "./modele";

// Un modèle → du texte Mermaid. Pur et déterministe : même modèle, même texte
// (décision 4 de CLAUDE.md). Les identifiants Mermaid sont générés (`a0`, `u3`)
// et jamais tirés des libellés : un libellé accentué ou ponctué ne doit pas
// pouvoir casser la syntaxe.

/** Un libellé entre guillemets dans un flowchart. */
function lib(t: string): string {
  return `"${t.replace(/"/g, "#quot;").replace(/\n/g, " ")}"`;
}

/** Texte libre d'un diagramme de séquence : `;` y termine une instruction et
 *  `#` y ouvre une entité. */
function texteSequence(t: string): string {
  // Une seule passe : échapper `#` puis `;` séparément réécrirait le `;` de
  // l'entité `#35;` qu'on vient de poser.
  return (
    t
      .replace(/\n/g, " ")
      .replace(/[#;]/g, (c) => (c === "#" ? "#35;" : "#59;"))
      .trim() || "…"
  );
}

/** Un identifiant ER : lettres ASCII, chiffres et `_` uniquement. */
function idEr(t: string): string {
  const s = t
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^A-Za-z0-9_]/g, "_")
    .replace(/_+/g, "_")
    .replace(/^_|_$/g, "");
  return /^[A-Za-z]/.test(s) ? s : `e_${s || "x"}`;
}

function casUtilisation(m: ModeleCasUtilisation): string {
  const l: string[] = ["flowchart LR"];
  const idActeur = new Map(m.acteurs.map((a, i) => [a.code, `a${i}`]));
  const idCas = new Map(m.cas.map((c, i) => [c.code, `u${i}`]));
  m.acteurs.forEach((a, i) => {
    const systeme = a.type === "systeme";
    l.push(`  a${i}${systeme ? `[[${lib(`⚙ ${a.nom}`)}]]` : `[${lib(`👤 ${a.nom}`)}]`}`);
  });
  l.push(`  subgraph sys[${lib(m.systeme)}]`);
  l.push("    direction TB");
  m.cas.forEach((c, i) => l.push(`    u${i}([${lib(c.nom)}])`));
  l.push("  end");
  for (const c of m.cas) {
    const u = idCas.get(c.code)!;
    for (const a of c.acteurs) {
      const id = idActeur.get(a);
      if (id) l.push(`  ${id} --- ${u}`);
    }
    for (const x of c.inclut ?? []) {
      const v = idCas.get(x);
      if (v) l.push(`  ${u} -. "«include»" .-> ${v}`);
    }
    for (const x of c.etend ?? []) {
      const v = idCas.get(x);
      if (v) l.push(`  ${u} -. "«extend»" .-> ${v}`);
    }
  }
  l.push("  classDef acteur fill:transparent,stroke:transparent;");
  m.acteurs.forEach((a, i) => {
    if (a.type !== "systeme") l.push(`  class a${i} acteur;`);
  });
  return l.join("\n");
}

/** MCT Merise : événements (formes arrondies), synchronisation (hexagone) quand
 *  une opération attend plusieurs événements, opération (rectangle), puis les
 *  événements qu'elle émet — qui peuvent à leur tour en déclencher une autre. */
function mct(m: ModeleMct): string {
  const l: string[] = ["flowchart TB"];
  const idEv = new Map(m.evenements.map((e, i) => [e.code, `e${i}`]));
  m.evenements.forEach((e, i) => {
    l.push(`  e${i}([${lib(e.nom)}])`);
    if (e.externe) l.push(`  class e${i} externe;`);
  });
  m.operations.forEach((o, i) => {
    const op = `o${i}`;
    l.push(`  ${op}[${lib(`⚙ ${o.nom}`)}]`);
    l.push(`  class ${op} operation;`);
    const entrees = o.declencheurs.map((d) => idEv.get(d)).filter((x): x is string => !!x);
    if (entrees.length > 1) {
      l.push(`  s${i}{{${lib(o.synchro ?? "ET")}}}`);
      for (const e of entrees) l.push(`  ${e} --> s${i}`);
      l.push(`  s${i} --> ${op}`);
    } else {
      for (const e of entrees) l.push(`  ${e} --> ${op}`);
    }
    for (const r of o.resultats) {
      const e = idEv.get(r.evenement);
      if (!e) continue;
      l.push(r.condition ? `  ${op} -->|${lib(r.condition)}| ${e}` : `  ${op} --> ${e}`);
    }
  });
  l.push("  classDef operation stroke-width:2px;");
  l.push("  classDef externe stroke-dasharray:4 3;");
  return l.join("\n");
}

function sequence(m: ModeleSequence): string {
  const l: string[] = ["sequenceDiagram"];
  const id = new Map(m.participants.map((p, i) => [p.code, `p${i}`]));
  // `actor` (silhouette) seulement quand le modèle dit `humain` : un couloir
  // dérivé n'a pas de type, et le dessiner en personne serait une supposition.
  m.participants.forEach((p, i) => {
    const mot = p.type === "humain" ? "actor" : "participant";
    l.push(`  ${mot} p${i} as ${texteSequence(p.nom)}`);
  });
  for (const e of m.elements) {
    if (e.genre === "message") {
      const de = id.get(e.de);
      const vers = id.get(e.vers);
      if (!de || !vers) continue;
      l.push(`  ${de}${e.retour ? "-->>" : "->>"}${vers}: ${texteSequence(e.texte)}`);
    } else {
      const sur = e.sur.map((s) => id.get(s)).filter((x): x is string => !!x);
      if (sur.length === 0) continue;
      const cible = sur.length > 1 ? `${sur[0]},${sur[sur.length - 1]}` : sur[0];
      l.push(`  Note over ${cible}: ${texteSequence(e.texte)}`);
    }
  }
  return l.join("\n");
}

/** Cardinalité Merise (`min,max`) d'une patte. */
function bornes(c: string): { min: "0" | "1"; max: "1" | "n" } {
  const [a, b] = c.replace(/\s/g, "").split(",");
  return {
    min: a === "1" ? "1" : "0",
    max: b === "1" ? "1" : "n",
  };
}

// En Merise, la cardinalité s'écrit **du côté de l'entité qui participe** ; en
// pattes de corbeau, le symbole se dessine **du côté opposé**. D'où l'échange :
// la cardinalité de A se dessine près de B, et inversement.
function marqueGauche(c: string): string {
  const { min, max } = bornes(c);
  return max === "1" ? (min === "1" ? "||" : "|o") : min === "1" ? "}|" : "}o";
}

function marqueDroite(c: string): string {
  const { min, max } = bornes(c);
  return max === "1" ? (min === "1" ? "||" : "o|") : min === "1" ? "|{" : "o{";
}

function mcd(m: ModeleMcd): string {
  const l: string[] = ["erDiagram"];
  for (const e of m.entites) {
    const attributs = e.attributs.map(
      (a) => `    ${idEr(a.type || "champ")} ${idEr(a.nom)}${a.cle ? " PK" : ""}`,
    );
    l.push(attributs.length ? `  ${idEr(e.nom)} {\n${attributs.join("\n")}\n  }` : `  ${idEr(e.nom)}`);
  }
  for (const a of m.associations) {
    const binaire = a.pattes.length === 2 && (a.attributs ?? []).length === 0;
    if (binaire) {
      const [p, q] = a.pattes;
      l.push(
        `  ${idEr(p.entite)} ${marqueGauche(q.cardinalite)}--${marqueDroite(p.cardinalite)} ${idEr(q.entite)} : ${lib(a.nom)}`,
      );
      continue;
    }
    // Association porteuse de données, ou à plus de deux pattes : elle devient
    // une boîte, reliée à chaque entité par sa cardinalité.
    const nom = idEr(`assoc_${a.nom}`);
    const attributs = (a.attributs ?? []).map((x) => `    ${idEr(x.type || "champ")} ${idEr(x.nom)}`);
    l.push(attributs.length ? `  ${nom} {\n${attributs.join("\n")}\n  }` : `  ${nom}`);
    for (const p of a.pattes) {
      l.push(`  ${idEr(p.entite)} ||--${marqueDroite(p.cardinalite)} ${nom} : ${lib(a.nom)}`);
    }
  }
  return l.join("\n");
}

export function versMermaid(m: Modele): string {
  switch (m.type) {
    case "cas-utilisation":
      return casUtilisation(m.modele);
    case "mct":
      return mct(m.modele);
    case "sequence":
      return sequence(m.modele);
    case "mcd":
      return mcd(m.modele);
    case "brut":
      return m.mermaid;
  }
}

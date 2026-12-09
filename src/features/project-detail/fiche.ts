// La fiche projet **décomposée** : de l'élément `fiche` ingéré, une structure
// que la page sait mettre en scène — promesse, problème, pour qui,
// périmètre, modules, décisions.
//
// Deux sources, dans cet ordre :
//  1. les blocs typés que `/solo-fiche` écrit (`probleme`,
//     `public`, `perimetre`, `tableau`, `decision`) — la forme voulue ;
//  2. à défaut, le bloc `analyse` d'une fiche écrite en prose, découpé selon
//     ses intertitres (`**Le problème.**`, `## Pour qui`…). Ce qui n'entre dans
//     aucune case reste lisible, dans `contexte` : rien n'est jeté.
//
// Pur et déterministe : la même fiche donne toujours la même décomposition
// (décision n° 4 de CLAUDE.md). Aucune devinette sur le sens : on lit des
// formes — un intertitre, une puce.

import type { NoeudConnaissance } from "../connaissance/RenduElement";

export interface Cible {
  nom: string;
  besoin: string;
  /** Code `P<n>` d'un persona du corpus, s'il est cité. */
  persona?: string;
}

export type EtatModule = "fait" | "partiel" | "prevu" | "abandonne" | "autre";

export interface ModuleFiche {
  nom: string;
  role: string;
  etat: string;
  etatNorme: EtatModule;
  /** Les colonnes au-delà de Module · Rôle · État. */
  autres: { cle: string; valeur: string }[];
}

export interface DecisionFiche {
  titre: string;
  corps: string;
  date?: string;
}

export interface FicheDecomposee {
  nom: string;
  promesse: string;
  description: string;
  probleme: string;
  douleurs: string[];
  publics: Cible[];
  dans: string[];
  hors: string[];
  modules: ModuleFiche[];
  decisions: DecisionFiche[];
  cartes: NoeudConnaissance[];
  /** La prose qu'aucune case n'a reprise. */
  contexte: string;
  /** Les blocs d'un type que la fiche ne met pas en scène. */
  autres: NoeudConnaissance[];
}

/* ── Petits outils ───────────────────────────────────────────────────────── */

function texte(v: unknown): string {
  return typeof v === "string" ? v.trim() : typeof v === "number" ? String(v) : "";
}

function liste(v: unknown): string[] {
  if (Array.isArray(v)) return v.map(texte).filter(Boolean);
  const s = texte(v);
  return s ? [s] : [];
}

function objet(v: unknown): Record<string, unknown> {
  return v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : {};
}

export function sansMarkdown(s: string): string {
  return s.replace(/\*\*|__|`/g, "").replace(/^#+\s*/, "").trim();
}

const RE_PUCE = /^\s*(?:[-*+]|\d+[.)])\s+(.*)$/;

function puces(corps: string): string[] {
  return corps
    .split("\n")
    .map((l) => RE_PUCE.exec(l)?.[1]?.trim())
    .filter((x): x is string => Boolean(x));
}

function sansPuces(corps: string): string {
  return corps
    .split("\n")
    .filter((l) => !RE_PUCE.test(l))
    .join("\n")
    .trim();
}

/** « **Nom** — besoin », « Nom : besoin », « Nom (P3) — besoin ». */
function versCible(s: string): Cible {
  const persona = /\bP\d+\b/.exec(s)?.[0];
  const [tete, ...reste] = s.split(/\s+[—–]\s+|\s*:\s+/);
  const nom = sansMarkdown(tete.replace(/\(?\bP\d+\b\)?/, "")).replace(/[.,;]$/, "");
  return { nom, besoin: reste.join(" — ").trim(), persona };
}

export function normerEtat(etat: string): EtatModule {
  const s = etat.toLowerCase();
  if (/abandon|retir|supprim/.test(s)) return "abandonne";
  if (/partiel|en cours|socle|wip|v1|avanc|bêta|beta/.test(s)) return "partiel";
  if (/prévu|prevu|à faire|a faire|todo|stub|vide|planifi|pas commenc|non commenc|dormant/.test(s))
    return "prevu";
  if (/fait|termin|stable|livr|complet|fonctionnel|ok\b|✅|en place|actif/.test(s)) return "fait";
  return "autre";
}

/* ── Les blocs typés ─────────────────────────────────────────────────────── */

function lignesTableau(n: NoeudConnaissance): { entetes: string[]; cellules: string[] }[] {
  const entetesProps = n.props.entetes ?? n.props.colonnes;
  if (Array.isArray(n.props.lignes)) {
    const entetes = Array.isArray(entetesProps) ? entetesProps.map(String) : [];
    return (n.props.lignes as unknown[])
      .filter(Array.isArray)
      .map((l) => ({ entetes, cellules: (l as unknown[]).map((c) => texte(c)) }));
  }
  const rangees = n.corps
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.startsWith("|") && !/^\|[\s|:-]+\|?$/.test(l))
    .map((l) =>
      l
        .replace(/^\||\|$/g, "")
        .split("|")
        .map((c) => c.trim()),
    );
  const [entetes = [], ...corps] = rangees;
  return corps.map((cellules) => ({ entetes, cellules }));
}

function versModules(blocs: NoeudConnaissance[]): ModuleFiche[] {
  return blocs.flatMap(lignesTableau).map(({ entetes, cellules }) => {
    const [nom = "", role = "", etat = "", ...reste] = cellules;
    return {
      nom: sansMarkdown(nom),
      role,
      etat: sansMarkdown(etat),
      etatNorme: normerEtat(etat),
      autres: reste.map((valeur, i) => ({ cle: entetes[i + 3] ?? `Colonne ${i + 4}`, valeur })),
    };
  });
}

function versDecisions(blocs: NoeudConnaissance[]): DecisionFiche[] {
  return blocs.flatMap((b) => {
    const titre = texte(b.props.titre);
    const date = texte(b.props.date) || undefined;
    if (titre) return [{ titre, corps: b.corps.trim(), date }];
    // Un bloc sans titre qui liste plusieurs décisions en donne une par puce.
    const items = puces(b.corps);
    const sources = items.length > 1 ? items : [b.corps.trim()];
    return sources.filter(Boolean).map((s) => {
      const premiere = s.split("\n")[0];
      const gras = /^\*\*(.+?)\*\*/.exec(premiere)?.[1];
      const coupe = gras ?? premiere.split(/\s+[—–:]\s+|\.\s/)[0];
      return { titre: sansMarkdown(coupe), corps: s, date };
    });
  });
}

/* ── Une fiche en prose : découpée par ses intertitres ───────────────────── */

type Case = "probleme" | "public" | "dans" | "hors" | "promesse";

function caseDe(intertitre: string): Case | null {
  const s = intertitre.toLowerCase();
  if (/hors[ -]p[ée]rim|hors champ|n'est pas|ne fait pas|exclu/.test(s)) return "hors";
  if (/p[ée]rim[èe]tre|scope|ce qu'il fait|ce que fait/.test(s)) return "dans";
  if (/pour qui|public|cible|utilisateur|persona/.test(s)) return "public";
  if (/probl[èe]me|douleur|pourquoi|besoin|constat/.test(s)) return "probleme";
  if (/promesse|en une phrase|vision/.test(s)) return "promesse";
  return null;
}

/** Les segments d'une prose : un intertitre (titre `#`, ou paragraphe ouvert
 *  par du gras terminé par « . » ou « : ») et ce qui le suit. */
function segments(corps: string): { titre: string; corps: string }[] {
  const out: { titre: string; corps: string }[] = [{ titre: "", corps: "" }];
  for (const ligne of corps.split("\n")) {
    const titre = /^#{1,6}\s+(.+)$/.exec(ligne)?.[1];
    const tete = /^\*\*([^*]+?)[.:]?\*\*[.:]?\s*(.*)$/.exec(ligne);
    if (titre) out.push({ titre, corps: "" });
    else if (tete && caseDe(tete[1]) != null) out.push({ titre: tete[1], corps: tete[2] ?? "" });
    else out[out.length - 1].corps += `${out[out.length - 1].corps ? "\n" : ""}${ligne}`;
  }
  return out.filter((s) => s.titre || s.corps.trim());
}

/* ── L'assemblage ────────────────────────────────────────────────────────── */

const TYPES_MIS_EN_SCENE = new Set([
  "titre",
  "analyse",
  "narratif",
  "probleme",
  "public",
  "perimetre",
  "tableau",
  "decision",
  "diagramme",
  "flux",
]);

export function decomposer(fiche: NoeudConnaissance, nomProjet: string): FicheDecomposee {
  const blocs = fiche.enfants;
  const deType = (...t: string[]) => blocs.filter((b) => t.includes(b.type_code));

  // Le titre : « Nom — promesse », ou le nom seul.
  const titre = deType("titre")[0]?.corps.trim() ?? "";
  const [nomTitre, ...promesseTitre] = titre.split(/\s+[—–]\s+/);
  let promesse = texte(fiche.props.promesse) || promesseTitre.join(" — ");
  const nom = sansMarkdown(nomTitre || nomProjet);

  // Blocs typés.
  const probBlocs = deType("probleme");
  let probleme = probBlocs.map((b) => sansPuces(b.corps)).filter(Boolean).join("\n\n");
  const douleurs = probBlocs.flatMap((b) => [...liste(b.props.douleurs), ...puces(b.corps)]);

  const publics: Cible[] = deType("public").flatMap((b) => [
    ...(Array.isArray(b.props.cibles) ? b.props.cibles : []).map((c) => {
      const o = objet(c);
      return {
        nom: texte(o.nom),
        besoin: texte(o.besoin),
        persona: texte(o.persona) || undefined,
      };
    }),
    ...puces(b.corps).map(versCible),
  ]).filter((c) => c.nom);

  const dans = deType("perimetre").flatMap((b) => liste(b.props.dans));
  const hors = deType("perimetre").flatMap((b) => liste(b.props.hors));

  // La prose : découpée, et chaque morceau rangé dans la case que son
  // intertitre désigne — seulement si le bloc typé n'a rien dit.
  const contexte: string[] = [];
  for (const b of deType("analyse", "narratif")) {
    for (const s of segments(b.corps)) {
      const c = caseDe(s.titre);
      const items = puces(s.corps);
      const prose = sansPuces(s.corps);
      if (c === "probleme" && !probBlocs.length) {
        probleme = [probleme, prose].filter(Boolean).join("\n\n");
        douleurs.push(...items);
      } else if (c === "public" && !deType("public").length) {
        if (items.length) publics.push(...items.map(versCible));
        else if (prose) publics.push(...prose.split(/\s*;\s*/).filter(Boolean).map(versCible));
      } else if (c === "dans" && !dans.length) {
        dans.push(...(items.length ? items : prose.split(/\s*;\s*/).filter(Boolean)));
      } else if (c === "hors" && !hors.length) {
        hors.push(...(items.length ? items : prose.split(/\s*;\s*/).filter(Boolean)));
      } else if (c === "promesse" && !promesse) {
        promesse = sansMarkdown(prose);
      } else {
        contexte.push(s.titre ? `**${s.titre}.** ${s.corps}` : s.corps);
      }
    }
  }
  if (fiche.corps.trim()) contexte.push(fiche.corps.trim());

  const description = texte(fiche.props.description);

  return {
    nom,
    promesse,
    description,
    probleme,
    douleurs,
    publics,
    dans,
    hors,
    modules: versModules(deType("tableau")),
    decisions: versDecisions(deType("decision")),
    cartes: deType("diagramme", "flux"),
    contexte: contexte.join("\n\n").trim(),
    autres: blocs.filter((b) => !TYPES_MIS_EN_SCENE.has(b.type_code)),
  };
}

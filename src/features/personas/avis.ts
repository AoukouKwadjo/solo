// Les avis des personas, lus dans les audits `.solo/audit/`.
//
// Une seule lecture pour deux onglets : Persona › Analyses montre tous les
// constats qui citent un persona, Idéation montre, sous chaque feature, action
// ou étape, ce que les personas en ont dit. La donnée n'existe qu'à un endroit
// (le treemap de l'audit) — l'idéation ne recopie pas les avis, elle les
// retrouve par le `code` qu'ils visent (`cible`).

import type { EtapeIdee } from "../../stores/windows";
import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import type { NoeudConnaissance } from "../connaissance/RenduElement";

export type Axe = "ux" | "tech" | "fonc" | "ideation" | "autre";

export const LIBELLE_AXE: Record<Axe, string> = {
  ux: "UI/UX",
  tech: "Technique",
  fonc: "Fonctionnel",
  ideation: "Idéation",
  autre: "Autre",
};

/** Le verdict du panel de personas sur un élément d'idéation. */
export type Verdict = "adopte" | "reserve" | "rejette";

export const LIBELLE_VERDICT: Record<Verdict, string> = {
  adopte: "adopté",
  reserve: "réservé",
  rejette: "rejeté",
};

export const COULEUR_VERDICT: Record<Verdict, "success" | "warning" | "failure"> = {
  adopte: "success",
  reserve: "warning",
  rejette: "failure",
};

export interface Constat {
  /** Titre de l'audit qui porte le constat. */
  audit: string;
  /** Nom du fichier d'audit (`2026-11-16_2119`) et sa date (`2026-11-16`). */
  auditCle: string;
  auditDate: string;
  /** Référence du constat (`UX-01`, `FONC-23`), `""` s'il n'en a pas. */
  ref: string;
  /** Le nom sans la référence. */
  titre: string;
  /** La description sans la liste de personas qui l'ouvre. */
  constat: string;
  /** Certitude déclarée (« plausible », « confirmé »…), `""` sinon. */
  certitude: string;
  /** Nature déclarée (« Manque fonctionnel », « Défaut »…), `""` sinon. */
  nature: string;
  /** Preuves (fichiers, lignes, sources), sans les rappels de personas ou d'app. */
  preuves: string[];
  contreMesure: string;
  verification: string;
  /** `P0`… `P3`, `""` si l'audit ne le dit pas. */
  priorite: string;
  /** `S`, `M`, `L`…, `""` si l'audit ne le dit pas. */
  effort: string;
  axe: Axe;
  /** Titre du treemap (ex. « Idéation · Mind map »). */
  groupe: string;
  /** Tuiles parentes dans un treemap hiérarchique (ex. l'app), `""` sinon. */
  parents: string;
  nom: string;
  severite: string;
  resume: string;
  description: string;
  items: string[];
  recommandation: string;
  personas: string[];
  /** Idéation : nom d'idéation (front-matter de l'audit), `""` sinon. */
  ideation: string;
  /** Idéation : étape de l'onglet Idéation que le treemap juge. */
  etape: EtapeIdee | null;
  /** Le scénario jugé (`scenario:` du nœud, sinon du treemap), `""` sans scénario. */
  scenario: string;
  /** Idéation : `code` de la feature, action, thème ou étape jugé. */
  cible: string;
  verdict: Verdict | null;
}

const ETAPES: readonly EtapeIdee[] = ["mindmap", "how-how", "sitemap", "priorites", "taches", "techno"];

function texte(v: unknown): string {
  return typeof v === "string" ? v : v == null ? "" : String(v);
}

function axeDe(titre: string, etape: EtapeIdee | null): Axe {
  const t = titre.toLowerCase();
  if (etape || t.startsWith("idéation") || t.startsWith("ideation")) return "ideation";
  if (t.startsWith("ui") || t.includes("ux")) return "ux";
  if (t.startsWith("tech")) return "tech";
  if (t.startsWith("fonc")) return "fonc";
  return "autre";
}

function etapeDe(v: unknown): EtapeIdee | null {
  const e = texte(v).trim() as EtapeIdee;
  return ETAPES.includes(e) ? e : null;
}

function verdictDe(v: unknown): Verdict | null {
  const t = texte(v)
    .trim()
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "");
  if (t.startsWith("adopt")) return "adopte";
  if (t.startsWith("reserv")) return "reserve";
  if (t.startsWith("rejet")) return "rejette";
  return null;
}

/** Rang d'une sévérité : plus grand = plus grave. */
export const RANG_SEVERITE: Record<string, number> = {
  critique: 4,
  eleve: 3,
  moyen: 2,
  faible: 1,
  info: 0,
};

export const LIBELLE_SEVERITE: Record<string, string> = {
  critique: "critique",
  eleve: "élevé",
  moyen: "moyen",
  faible: "faible",
  info: "info",
};

/** Un résumé d'audit qui porte au moins un constat citant un persona. */
export interface AuditPersonas {
  cle: string;
  date: string;
  titre: string;
  /** Le bloc `::: analyse` (markdown) : périmètre, méthode, limites. */
  analyse: string;
  /** L'idéation jugée (`ideation:` du front-matter), `""` pour l'audit d'une app. */
  ideation: string;
  /** Les scénarios de l'idéation (`scenarios:` du front-matter), dans l'ordre où
   *  on les vit : chaque avis désigne le sien par son `code`. */
  scenarios: Scenario[];
}

export interface Scenario {
  code: string;
  titre: string;
}

function scenariosDe(v: unknown): Scenario[] {
  if (!Array.isArray(v)) return [];
  return v
    .map((s) =>
      typeof s === "object" && s !== null
        ? { code: texte((s as Record<string, unknown>).code), titre: texte((s as Record<string, unknown>).titre) }
        : { code: texte(s), titre: texte(s) },
    )
    .filter((s) => s.code)
    .map((s) => ({ ...s, titre: s.titre || s.code }));
}

/** Le texte entre deux marqueurs `**X** :` d'une recommandation. */
function section(texte: string, marqueur: string): string {
  const re = new RegExp(
    String.raw`\*\*${marqueur}\*\*\s*:?\s*([\s\S]*?)(?=\n\s*\*\*[^*\n]+\*\*\s*:|$)`,
    "i",
  );
  return re.exec(texte)?.[1]?.trim() ?? "";
}

/** Ce que le texte libre de l'audit dit sans le structurer. */
function lire(nom: string, description: string, items: string[], recommandation: string) {
  const r = /^([A-Z]{2,6}-\d+)\s+(.*)$/.exec(nom.trim());
  // « **P1 Ibrahim, P2 Aïcha** — … » : la liste de personas ouvre la description.
  let constat = description.replace(/^\s*\*\*[^*]*\bP\d{1,2}\b[^*]*\*\*\s*[—–-]\s*/, "");
  let certitude = "";
  const fin = /\n\s*_([^_\n]+)_\s*$/.exec(constat);
  if (fin) {
    certitude = fin[1].trim();
    constat = constat.slice(0, fin.index).trim();
  }
  // « Type : Manque fonctionnel » : la nature du constat, pas une preuve.
  const nature = items
    .map((i) => /^\s*type\s*:\s*(.+)$/i.exec(i)?.[1]?.trim())
    .find(Boolean) ?? "";
  const preuves = items
    .filter((i) => !/^\s*(personas?|app|type)\s*:/i.test(i))
    .flatMap((i) => i.replace(/^\s*preuves?\s*:\s*/i, "").split(" · "))
    .map((i) => i.trim())
    .filter(Boolean);
  const prio = /\*\*Priorit[ée]\*\*\s*:\s*(P\d)(?:\s*·\s*effort\s*([A-Za-z]+))?/i.exec(recommandation);
  const balise = /\*\*Contre-mesure\*\*/i.test(recommandation);
  return {
    ref: r?.[1] ?? "",
    titre: r?.[2] ?? nom,
    constat,
    certitude,
    nature,
    preuves,
    contreMesure: balise ? section(recommandation, "Contre-mesure") : recommandation,
    verification: section(recommandation, "V[ée]rification"),
    priorite: prio?.[1]?.toUpperCase() ?? "",
    effort: prio?.[2]?.toUpperCase() ?? "",
  };
}

/** Les audits qui citent au moins un persona, du plus récent au plus ancien. */
export function auditsDe(elements: ElementConnaissance[], constats: Constat[]): AuditPersonas[] {
  const cles = new Set(constats.map((c) => c.auditCle));
  return construireArbre(elements)
    .filter((n) => n.type_code === "audit" && cles.has(n.cle ?? ""))
    .map((n) => {
      const cle = n.cle ?? "";
      return {
        cle,
        date: dateDe(cle, n),
        titre: n.enfants.find((e) => e.type_code === "titre")?.corps?.trim() || cle,
        analyse: n.enfants.find((e) => e.type_code === "analyse")?.corps?.trim() ?? "",
        ideation: texte(n.props?.ideation),
        scenarios: scenariosDe(n.props?.scenarios),
      };
    })
    // Le plus récent d'abord, par DATE : trier sur la clé faisait passer
    // `ideation-…` devant tout audit daté, et une idéation devant une autre par
    // ordre alphabétique.
    .sort((a, b) => b.date.localeCompare(a.date) || b.cle.localeCompare(a.cle));
}

function dateDe(cle: string, n: NoeudConnaissance): string {
  const d = /^\d{4}-\d{2}-\d{2}/.exec(cle)?.[0];
  return d ?? texte(n.props?.date);
}

/** Les codes `P<n>` cités — c'est le lien avec les fiches persona. */
export function personasCites(...textes: string[]): string[] {
  const codes = new Set<string>();
  for (const t of textes) for (const m of t.matchAll(/\bP(\d{1,2})\b/g)) codes.add(`P${m[1]}`);
  return [...codes].sort((a, b) => Number(a.slice(1)) - Number(b.slice(1)));
}

/** Les constats des audits qui citent au moins un persona. */
export function constatsDe(elements: ElementConnaissance[]): Constat[] {
  const v: Constat[] = [];
  const audits = construireArbre(elements).filter((n) => n.type_code === "audit");
  for (const audit of audits) {
    const titreAudit =
      audit.enfants.find((e) => e.type_code === "titre")?.corps?.trim() || audit.cle || "";
    const auditCle = audit.cle ?? "";
    const auditDate = dateDe(auditCle, audit);
    const ideation = texte(audit.props?.ideation);
    const parcourir = (n: NoeudConnaissance) => {
      if (n.type_code === "treemap") {
        const groupe = texte(n.props?.titre);
        const etape = etapeDe(n.props?.etape);
        const scenarioTreemap = texte(n.props?.scenario);
        const axe = axeDe(groupe, etape);
        // Un treemap peut être hiérarchique (une tuile par app, les constats
        // dans ses `enfants`) : on descend, en gardant le chemin des parents.
        const noeuds = Array.isArray(n.props?.noeuds)
          ? (n.props.noeuds as Record<string, unknown>[])
          : [];
        const visiter = (c: Record<string, unknown>, chemin: string[]) => {
          const enfants = Array.isArray(c.enfants) ? (c.enfants as Record<string, unknown>[]) : [];
          enfants.forEach((e) => visiter(e, [...chemin, texte(c.nom)]));
          const description = texte(c.description);
          const items = Array.isArray(c.items) ? c.items.map(texte) : [];
          const personas = personasCites(description, ...items);
          if (personas.length === 0) return;
          const recommandation = texte(c.recommandation);
          v.push({
            ...lire(texte(c.nom), description, items, recommandation),
            audit: titreAudit,
            auditCle,
            auditDate,
            axe,
            groupe,
            parents: chemin.filter(Boolean).join(" › "),
            nom: texte(c.nom),
            severite: texte(c.severite) || "info",
            resume: texte(c.resume),
            description,
            items,
            recommandation,
            personas,
            ideation,
            etape,
            scenario: texte(c.scenario).trim() || scenarioTreemap,
            cible: texte(c.cible).trim(),
            verdict: verdictDe(c.verdict),
          });
        };
        noeuds.forEach((c) => visiter(c, []));
      }
      n.enfants.forEach(parcourir);
    };
    parcourir(audit);
  }
  return v;
}

/** Les avis d'idéation, indexés par le `code` qu'ils visent. */
export function avisParCible(constats: Constat[], ideation: string): Map<string, Constat[]> {
  const m = new Map<string, Constat[]>();
  for (const c of constats) {
    if (c.axe !== "ideation" || !c.cible) continue;
    if (ideation && c.ideation && c.ideation !== ideation) continue;
    const l = m.get(c.cible) ?? [];
    l.push(c);
    m.set(c.cible, l);
  }
  return m;
}

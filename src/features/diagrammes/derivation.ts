import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import type { NoeudConnaissance } from "../connaissance/RenduElement";
import type {
  Acteur,
  Attribut,
  Association,
  Candidat,
  CasUtilisation,
  ElementSequence,
  Entite,
  Evenement,
  ModeleCasUtilisation,
  ModeleMcd,
  ModeleMct,
  ModeleSequence,
  Operation,
  Participant,
  TypeDiagramme,
} from "./modele";

// D'où sort chaque diagramme — fonctions pures, sans état, sans appel réseau.
//
// ## L'ordre des sources
//
// 1. Les fichiers `.solo/diagramme/<type>/<x>.md` écrits par la commande du
//    diagramme : **décidés** par Claude, ils passent en premier.
// 2. À défaut, une dérivation de ce que le projet sait déjà. Un fichier qui
//    déclare `workflow: <cle>` (ou `source:`) en front-matter efface le dérivé
//    de cette même source : on ne montre pas deux versions de la même chose.
//
// ## Ce qu'une dérivation s'interdit
//
// Elle ne devine aucun sens. Un couloir de swimlane devient un acteur parce
// que c'est ce qu'il est dans le fichier, pas parce qu'on a jugé qu'il en était
// un. Les hypothèses qu'elle fait malgré tout (cardinalités d'une clé
// étrangère) sont **écrites** dans la description du diagramme.

/* ── utilitaires ─────────────────────────────────────────────────────────── */

function str(v: unknown): string {
  return typeof v === "string" ? v : typeof v === "number" ? String(v) : "";
}

function liste(v: unknown): unknown[] {
  return Array.isArray(v) ? v : [];
}

function objets(v: unknown): Record<string, unknown>[] {
  return liste(v).filter(
    (x): x is Record<string, unknown> => typeof x === "object" && x !== null,
  );
}

function aplatir(noeuds: NoeudConnaissance[]): NoeudConnaissance[] {
  const v: NoeudConnaissance[] = [];
  const pousser = (n: NoeudConnaissance) => {
    v.push(n);
    n.enfants.forEach(pousser);
  };
  noeuds.forEach(pousser);
  return v;
}

function lisible(cle: string | null): string {
  if (!cle) return "—";
  return cle.charAt(0).toUpperCase() + cle.slice(1).replace(/[-_]/g, " ");
}

function prefixeIdeation(n: NoeudConnaissance): string {
  const i = str(n.props?.ideation);
  return i ? `${i} · ` : "";
}

function estRetenue(n: NoeudConnaissance): boolean {
  return n.props?.retenu === true || n.props?.retenu === "true";
}

function codeDe(n: NoeudConnaissance): string {
  return str(n.props?.code) || n.cle || "";
}

function titreDe(n: NoeudConnaissance): string {
  return str(n.props?.titre) || str(n.props?.nom) || n.cle || codeDe(n);
}

/** La prose d'un fichier : son `titre` et son `analyse`, dans l'ordre. */
function prose(enfants: NoeudConnaissance[]): string {
  return enfants
    .filter((e) => e.type_code === "titre" || e.type_code === "analyse")
    .map((e) => (e.type_code === "titre" ? `**${e.corps.trim()}**` : e.corps.trim()))
    .filter(Boolean)
    .join("\n\n");
}

/* ── 1. fichiers dédiés ──────────────────────────────────────────────────── */

function lireCasUtilisation(p: Record<string, unknown>, titre: string): ModeleCasUtilisation {
  const acteurs: Acteur[] = objets(p.acteurs).map((a) => {
    const code = str(a.code) || str(a.nom);
    return { code, nom: str(a.nom) || code, type: str(a.type) || undefined };
  });
  const cas: CasUtilisation[] = objets(p.cas).map((c) => ({
    code: str(c.code) || str(c.nom),
    nom: str(c.nom) || str(c.code),
    acteurs: liste(c.acteurs).map(str).filter(Boolean),
    inclut: liste(c.inclut).map(str).filter(Boolean),
    etend: liste(c.etend).map(str).filter(Boolean),
  }));
  return { systeme: str(p.systeme) || titre, acteurs, cas };
}

function lireMct(p: Record<string, unknown>): ModeleMct {
  const evenements: Evenement[] = objets(p.evenements).map((e) => ({
    code: str(e.code) || str(e.nom),
    nom: str(e.nom) || str(e.code),
    externe: e.externe === true || e.externe === "true",
  }));
  const operations: Operation[] = objets(p.operations).map((o) => ({
    code: str(o.code) || str(o.nom),
    nom: str(o.nom) || str(o.code),
    declencheurs: liste(o.declencheurs).map(str).filter(Boolean),
    synchro: str(o.synchro).toUpperCase() === "OU" ? "OU" : "ET",
    resultats: liste(o.resultats)
      .map((r) =>
        typeof r === "string"
          ? { evenement: r }
          : typeof r === "object" && r !== null
            ? {
                evenement: str((r as Record<string, unknown>).evenement),
                condition: str((r as Record<string, unknown>).condition) || undefined,
              }
            : { evenement: "" },
      )
      .filter((r) => r.evenement),
  }));
  // Un événement cité sans être déclaré se dessine quand même, sous son code :
  // l'omettre couperait la chaîne en silence.
  const connus = new Set(evenements.map((e) => e.code));
  for (const o of operations)
    for (const c of [...o.declencheurs, ...o.resultats.map((r) => r.evenement)])
      if (!connus.has(c)) {
        connus.add(c);
        evenements.push({ code: c, nom: c });
      }
  return { evenements, operations };
}

function lireSequence(p: Record<string, unknown>): ModeleSequence {
  const participants: Participant[] = objets(p.participants).map((x) => {
    const code = str(x.code) || str(x.nom);
    return { code, nom: str(x.nom) || code, type: str(x.type) || undefined };
  });
  const elements: ElementSequence[] = objets(p.messages).map((m) =>
    str(m.note)
      ? {
          genre: "note" as const,
          sur: Array.isArray(m.sur) ? m.sur.map(str) : [str(m.sur) || str(m.de)],
          texte: str(m.note),
        }
      : {
          genre: "message" as const,
          de: str(m.de),
          vers: str(m.vers),
          texte: str(m.texte),
          retour: m.retour === true || m.retour === "true",
        },
  );
  completerParticipants(participants, elements);
  return { participants, elements };
}

function lireAttributs(v: unknown): Attribut[] {
  return liste(v)
    .map((a) =>
      typeof a === "string"
        ? { nom: a }
        : typeof a === "object" && a !== null
          ? {
              nom: str((a as Record<string, unknown>).nom),
              type: str((a as Record<string, unknown>).type) || undefined,
              cle:
                (a as Record<string, unknown>).cle === true ||
                (a as Record<string, unknown>).cle === "true",
            }
          : { nom: "" },
    )
    .filter((a) => a.nom);
}

function lireMcd(p: Record<string, unknown>): ModeleMcd {
  const entites: Entite[] = objets(p.entites).map((e) => ({
    nom: str(e.nom),
    attributs: lireAttributs(e.attributs),
  }));
  const associations: Association[] = objets(p.associations).map((a) => ({
    nom: str(a.nom),
    pattes: objets(a.entites ?? a.pattes).map((x) => ({
      entite: str(x.entite),
      cardinalite: str(x.cardinalite) || "0,n",
    })),
    attributs: lireAttributs(a.attributs),
  }));
  return { entites, associations };
}

function fichiersDedies(type: TypeDiagramme, racines: NoeudConnaissance[]): Candidat[] {
  return racines
    .filter((r) => r.type_code === `diagramme-${type}`)
    .sort((a, b) => (a.cle ?? "").localeCompare(b.cle ?? ""))
    .flatMap((r): Candidat[] => {
      const titre =
        str(r.props?.titre) ||
        r.enfants.find((e) => e.type_code === "titre")?.corps.trim() ||
        lisible(r.cle);
      const commun = {
        cle: `fichier:${r.cle}`,
        libelle: titre,
        origine: "fichier" as const,
        source: `.solo/diagramme/${type}/${r.cle}.md`,
        description: prose(r.enfants),
        remplace: str(r.props?.workflow) || str(r.props?.source) || undefined,
      };
      const bloc = r.enfants.find((e) => e.type_code === type);
      if (bloc) {
        const p = bloc.props ?? {};
        switch (type) {
          case "cas-utilisation":
            return [{ ...commun, modele: { type, modele: lireCasUtilisation(p, titre) } }];
          case "mct":
            return [{ ...commun, modele: { type, modele: lireMct(p) } }];
          case "sequence":
            return [{ ...commun, modele: { type, modele: lireSequence(p) } }];
          case "mcd":
            return [{ ...commun, modele: { type, modele: lireMcd(p) } }];
        }
      }
      const brut = r.enfants.find((e) => e.type_code === "diagramme" || e.type_code === "flux");
      if (brut) return [{ ...commun, modele: { type: "brut", mermaid: brut.corps } }];
      return [];
    });
}

/* ── 2. dérivations ──────────────────────────────────────────────────────── */

interface Swimlane {
  racine: NoeudConnaissance;
  couloirs: string[];
  etapes: { couloir: string; nom: string; type: string }[];
}

function swimlanes(racines: NoeudConnaissance[]): Swimlane[] {
  return racines
    .filter((r) => r.type_code === "idee-workflow")
    .sort((a, b) => `${prefixeIdeation(a)}${a.cle}`.localeCompare(`${prefixeIdeation(b)}${b.cle}`))
    .flatMap((racine) => {
      const bloc = racine.enfants.find((e) =>
        ["swimlane", "bpmn", "couloirs"].includes(e.type_code),
      );
      if (!bloc) return [];
      const etapes = objets(bloc.props?.etapes)
        .map((e) => ({
          couloir: str(e.couloir),
          nom: str(e.nom) || str(e.titre),
          type: str(e.type) || "action",
        }))
        .filter((e) => e.couloir && e.nom);
      const couloirs = liste(bloc.props?.couloirs).map(str).filter(Boolean);
      for (const e of etapes) if (!couloirs.includes(e.couloir)) couloirs.push(e.couloir);
      return etapes.length > 0 ? [{ racine, couloirs, etapes }] : [];
    });
}

function derivesCasUtilisation(racines: NoeudConnaissance[]): Candidat[] {
  return swimlanes(racines).flatMap(({ racine, couloirs, etapes }) => {
    const codeCouloir = new Map(couloirs.map((c, i) => [c, `a${i}`]));
    const vus = new Set<string>();
    const cas: CasUtilisation[] = [];
    for (const e of etapes) {
      if (e.type !== "action" && e.type !== "decision") continue;
      if (vus.has(e.nom)) continue;
      vus.add(e.nom);
      cas.push({ code: `c${cas.length}`, nom: e.nom, acteurs: [codeCouloir.get(e.couloir)!] });
    }
    if (cas.length === 0) return [];
    const utilises = new Set(cas.flatMap((c) => c.acteurs));
    const titre = lisible(racine.cle);
    return [
      {
        cle: `derive:${racine.cle}`,
        libelle: `${prefixeIdeation(racine)}${titre}`,
        origine: "derive",
        source: `workflow ${racine.cle}`,
        remplace: racine.cle ?? undefined,
        description:
          `Dérivé du workflow « ${titre} » : chaque couloir devient un acteur, ` +
          `chaque étape d'action ou de décision un cas d'utilisation. Ni inclusion ` +
          `ni extension ne se déduisent d'un swimlane. Pour un diagramme décidé, ` +
          `lance \`/solo-cas-utilisation\`.`,
        modele: {
          type: "cas-utilisation",
          modele: {
            systeme: titre,
            acteurs: couloirs
              .map((c) => ({ code: codeCouloir.get(c)!, nom: c }))
              .filter((a) => utilises.has(a.code)),
            cas,
          },
        },
      },
    ];
  });
}

function completerParticipants(participants: Participant[], elements: ElementSequence[]) {
  const connus = new Set(participants.map((p) => p.code));
  const ajouter = (c: string) => {
    if (c && !connus.has(c)) {
      connus.add(c);
      participants.push({ code: c, nom: c });
    }
  };
  for (const e of elements) {
    if (e.genre === "message") {
      ajouter(e.de);
      ajouter(e.vers);
    } else e.sur.forEach(ajouter);
  }
}

/** Les étapes **importantes** d'un workflow : les passages d'un couloir à un
 *  autre, les décisions, le début et la fin. Les actions qui s'enchaînent dans
 *  un même couloir sont résumées en une note (« + 3 étapes ») — elles ne
 *  disent rien de l'échange entre participants. */
function derivesSequence(racines: NoeudConnaissance[]): Candidat[] {
  return swimlanes(racines).flatMap(({ racine, couloirs, etapes }) => {
    const participants: Participant[] = couloirs.map((c) => ({ code: c, nom: c }));
    const elements: ElementSequence[] = [];
    let precedente: (typeof etapes)[number] | null = null;
    let silencieuses: string[] = [];
    const vider = (couloir: string) => {
      if (silencieuses.length === 0) return;
      elements.push({
        genre: "note",
        sur: [couloir],
        texte:
          silencieuses.length === 1
            ? silencieuses[0]
            : `+ ${silencieuses.length} étapes (${silencieuses[0]}…)`,
      });
      silencieuses = [];
    };
    for (const e of etapes) {
      const texte = e.type === "decision" ? `${e.nom} ?` : e.nom;
      if (!precedente) {
        elements.push({ genre: "note", sur: [e.couloir], texte });
      } else if (e.couloir !== precedente.couloir) {
        vider(precedente.couloir);
        elements.push({ genre: "message", de: precedente.couloir, vers: e.couloir, texte });
      } else if (e.type !== "action") {
        vider(e.couloir);
        elements.push({ genre: "note", sur: [e.couloir], texte });
      } else {
        silencieuses.push(e.nom);
      }
      precedente = e;
    }
    if (precedente) vider(precedente.couloir);
    const titre = lisible(racine.cle);
    return [
      {
        cle: `derive:${racine.cle}`,
        libelle: `${prefixeIdeation(racine)}${titre}`,
        origine: "derive",
        source: `workflow ${racine.cle}`,
        remplace: racine.cle ?? undefined,
        description:
          `Dérivé du workflow « ${titre} » : un participant par couloir, une flèche ` +
          `à chaque passage d'un couloir à un autre ; décisions, début et fin en ` +
          `notes, actions d'un même couloir résumées. Pour une séquence décidée ` +
          `(messages réels, retours), lance \`/solo-sequence\`.`,
        modele: { type: "sequence", modele: { participants, elements } },
      },
    ];
  });
}

/** Les dépendances `depend_de` déclarées, tous fichiers confondus : une action
 *  d'un principe peut attendre une action d'un autre. */
function dependances(tous: NoeudConnaissance[]): Map<string, string[]> {
  const deps = new Map<string, string[]>();
  for (const bloc of tous.filter((n) => n.type_code === "relations")) {
    for (const l of objets(bloc.props?.liens)) {
      if (str(l.type) !== "depend_de") continue;
      const de = str(l.de);
      const vers = str(l.vers);
      if (!de || !vers) continue;
      deps.set(de, [...(deps.get(de) ?? []), vers]);
    }
  }
  return deps;
}

function derivesMct(racines: NoeudConnaissance[]): Candidat[] {
  const tous = aplatir(racines);
  const deps = dependances(tous);
  const titreParCode = new Map(
    tous.filter((n) => n.type_code === "action").map((n) => [codeDe(n), titreDe(n)]),
  );
  return racines
    .filter((r) => r.type_code === "idee-how-how")
    .sort((a, b) => `${prefixeIdeation(a)}${a.cle}`.localeCompare(`${prefixeIdeation(b)}${b.cle}`))
    .flatMap((racine): Candidat[] => {
      const actions = aplatir([racine]).filter((n) => n.type_code === "action" && estRetenue(n));
      if (actions.length === 0) return [];
      const dansLePerimetre = new Set(actions.map(codeDe));
      const titre = lisible(racine.cle);
      const evenements = new Map<string, Evenement>();
      const debut = `ev-debut-${racine.cle}`;
      const operations: Operation[] = actions.map((a) => {
        const code = codeDe(a);
        const prealables = deps.get(code) ?? [];
        const declencheurs =
          prealables.length > 0
            ? prealables.map((v) => {
                const ev = `ev-${v}`;
                if (!evenements.has(ev))
                  evenements.set(ev, {
                    code: ev,
                    nom: `${titreParCode.get(v) ?? v} — réalisée`,
                    externe: !dansLePerimetre.has(v),
                  });
                return ev;
              })
            : [debut];
        if (prealables.length === 0 && !evenements.has(debut))
          evenements.set(debut, { code: debut, nom: `Décision d'appliquer « ${titre} »`, externe: true });
        const resultat = `ev-${code}`;
        if (!evenements.has(resultat))
          evenements.set(resultat, { code: resultat, nom: `${titreDe(a)} — réalisée` });
        return {
          code,
          nom: titreDe(a),
          declencheurs,
          synchro: "ET" as const,
          resultats: [{ evenement: resultat }],
        };
      });
      return [
        {
          cle: `derive:${racine.cle}`,
          libelle: `${prefixeIdeation(racine)}${titre}`,
          origine: "derive",
          source: `How-How ${racine.cle}`,
          remplace: racine.cle ?? undefined,
          description:
            `Dérivé des actions retenues du How-How « ${titre} » et de leurs ` +
            `\`depend_de\` : chaque action devient une opération, déclenchée par la ` +
            `fin de ses prérequis (synchronisation ET quand il y en a plusieurs). ` +
            `Les prérequis hors de ce principe sont des événements externes. Pour ` +
            `un MCT décidé (règles d'émission, conditions), lance \`/solo-mct\`.`,
          modele: {
            type: "mct",
            modele: { evenements: [...evenements.values()], operations },
          },
        },
      ];
    });
}

/** La table référencée par une colonne `<x>_id`, si elle existe. */
function tableReferencee(colonne: string, tables: Set<string>): string | null {
  if (!colonne.endsWith("_id")) return null;
  const base = colonne.slice(0, -3);
  for (const t of [base, `${base}s`, `${base}x`]) if (tables.has(t)) return t;
  return null;
}

function derivesMcd(racines: NoeudConnaissance[]): Candidat[] {
  const racine = racines.find((r) => r.type_code === "db-db");
  const dico = racine && aplatir([racine]).find((n) => n.type_code === "dictionnaire");
  if (!dico) return [];
  const colonnes = objets(dico.props?.colonnes).map((c) => ({
    table: str(c.table),
    colonne: str(c.colonne),
    type: str(c.type),
    pri: str(c.cle).toUpperCase().includes("PRI"),
    ref: str(c.ref) || str(c.reference),
  }));
  const tables = new Set(colonnes.map((c) => c.table).filter(Boolean));
  const parTable = new Map<string, typeof colonnes>();
  for (const c of colonnes) {
    if (!c.table || !c.colonne) continue;
    parTable.set(c.table, [...(parTable.get(c.table) ?? []), c]);
  }

  const entites: Entite[] = [];
  const associations: Association[] = [];
  for (const [table, cols] of parTable) {
    const refs = cols.map((c) => ({
      ...c,
      cible: c.ref && tables.has(c.ref) ? c.ref : tableReferencee(c.colonne, tables),
    }));
    const etrangeres = refs.filter((c) => c.cible);
    // Une table de liaison pure (toutes ses colonnes sont des clés étrangères
    // qui forment la clé) n'est pas une entité en Merise : c'est une
    // association n-n.
    if (etrangeres.length >= 2 && etrangeres.length === refs.length && refs.every((c) => c.pri)) {
      associations.push({
        nom: table,
        pattes: etrangeres.map((c) => ({ entite: c.cible!, cardinalite: "0,n" })),
      });
      continue;
    }
    entites.push({
      nom: table,
      attributs: refs
        .filter((c) => !c.cible)
        .map((c) => ({ nom: c.colonne, type: c.type || undefined, cle: c.pri })),
    });
    for (const c of etrangeres) {
      associations.push({
        nom: c.colonne,
        pattes: [
          { entite: table, cardinalite: "1,1" },
          { entite: c.cible!, cardinalite: "0,n" },
        ],
      });
    }
  }
  if (entites.length === 0) return [];
  return [
    {
      cle: "derive:db",
      libelle: "Base de données (db/db.md)",
      origine: "derive",
      source: "db/db.md",
      remplace: "db",
      description:
        "Dérivé du dictionnaire de `.solo/db/db.md` : une table devient une entité, " +
        "une colonne `<table>_id` une association — **cardinalités supposées 1,1 " +
        "côté porteur et 0,n côté référencé**, le dictionnaire ne dit pas si la " +
        "colonne est facultative. Une table de liaison pure devient une association " +
        "n-n. Pour un MCD décidé (noms d'associations, cardinalités réelles), lance " +
        "`/solo-mcd`.",
      modele: { type: "mcd", modele: { entites, associations } },
    },
  ];
}

const DERIVATIONS: Record<TypeDiagramme, (r: NoeudConnaissance[]) => Candidat[]> = {
  "cas-utilisation": derivesCasUtilisation,
  mct: derivesMct,
  sequence: derivesSequence,
  mcd: derivesMcd,
};

/** Tous les diagrammes d'un type : fichiers dédiés d'abord, puis les dérivés
 *  dont aucun fichier n'a pris la place. */
export function candidats(type: TypeDiagramme, elements: ElementConnaissance[]): Candidat[] {
  const racines = construireArbre(elements);
  const fichiers = fichiersDedies(type, racines);
  const remplaces = new Set(fichiers.map((f) => f.remplace).filter(Boolean));
  const derives = DERIVATIONS[type](racines).filter(
    (d) => !d.remplace || !remplaces.has(d.remplace),
  );
  return [...fichiers, ...derives];
}

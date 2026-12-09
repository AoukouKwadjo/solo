// La dictée : des mots-clés prononcés deviennent une mise en forme. On dicte
// « titre réunion de lundi », la ligne devient `## réunion de lundi` ; on dicte
// « gras important fin du gras », on obtient `**important**`.
//
// Pur et déterministe : une ligne entre, une ligne sort. Le vocabulaire est une
// table, affichée telle quelle dans l'aide de l'éditeur — il n'existe qu'ici.
// Insensible à la casse et aux accents (un clavier vocal met une majuscule en
// début de phrase, et « numéro » arrive parfois sans accent).

import {
  ajouterAuCorps,
  ajouterRangee,
  avecCode,
  blocParCode,
  remplacerCorps,
  supprimerBloc,
  trouverBlocs,
  codeDuBloc,
  prefixeDe,
  type BlocRepere,
  type Modif,
} from "./blocs";

export interface RegleDictee {
  dire: string;
  fait: string;
}

/** L'aide, dans l'ordre où on s'en sert. */
export const AIDE_DICTEE: RegleDictee[] = [
  { dire: "grand titre …", fait: "titre de niveau 1" },
  { dire: "titre …", fait: "titre de niveau 2" },
  { dire: "sous-titre …", fait: "titre de niveau 3" },
  { dire: "puce …", fait: "élément de liste" },
  { dire: "numéro …", fait: "liste numérotée (suit la précédente)" },
  { dire: "case à cocher …", fait: "tâche à cocher" },
  { dire: "citation …", fait: "citation" },
  { dire: "gras … fin du gras", fait: "**gras** — « fin » tout court referme aussi" },
  { dire: "italique … fin de l'italique", fait: "_italique_" },
  { dire: "barré … fin du barré", fait: "~~barré~~" },
  { dire: "code … fin du code", fait: "`code`" },
  { dire: "mention … fin de mention", fait: "[[élément]] — retrouvé par son code ou son titre" },
  { dire: "lien … vers … fin du lien", fait: "[texte](adresse) — « point » devient « . »" },
  { dire: "commande … fin de commande", fait: "bloc de commande (terminal)" },
  { dire: "tableau a, b, c fin du tableau", fait: "tableau (ces colonnes en en-tête), identifié stx1, stx2…" },
  { dire: "décision … fin de décision", fait: "bloc décision, identifié sdx1, sdx2…" },
  { dire: "ajoute a, b au tableau", fait: "une ligne de plus au tableau le plus proche au-dessus" },
  { dire: "ajoute … à la décision 2", fait: "une ligne de plus dans la 2ᵉ décision de la note" },
  { dire: "ajoute … dans le dernier tableau", fait: "le dernier de la note ; « dans stx1 » vise par l'identifiant" },
  { dire: "ajoute une ligne a, b", fait: "une ligne de plus au tableau au-dessus" },
  { dire: "remplace la décision par …", fait: "le contenu de ce bloc remplacé" },
  { dire: "supprime le tableau 2", fait: "ce bloc retiré (Annuler le remet)" },
  { dire: "à la ligne / nouvelle ligne", fait: "retour à la ligne" },
  { dire: "nouveau paragraphe", fait: "ligne vide" },
  { dire: "… espace", fait: "une espace, dit en fin de phrase" },
];

/** Un caractère sans accent ni majuscule, **de même longueur** : les positions
 *  trouvées dans le texte normalisé valent dans le texte d'origine. */
function normaliser(s: string): string {
  let out = "";
  for (const c of s) {
    const base = c.normalize("NFD")[0] ?? c;
    out += base.length === c.length ? base.toLowerCase() : c.toLowerCase();
  }
  return out;
}

/** Résout les mots d'une mention dictée en un code, ou rien. */
export type ResoudreMention = (mots: string) => string | null;

/** Le premier identifiant libre pour un type de bloc (`stx1`…), compte tenu du
 *  document et de la ligne en cours. Sans lui, les blocs dictés n'en ont pas. */
export type ProchainCode = (type: string, enCours: string) => string;

const DEBUTS: [RegExp, string][] = [
  [/^grand titre[ ,.:]+/, "# "],
  [/^titre (?:un|1)[ ,.:]+/, "# "],
  [/^titre (?:deux|2)[ ,.:]+/, "## "],
  [/^titre (?:trois|3)[ ,.:]+/, "### "],
  [/^sous[- ]titre[ ,.:]+/, "### "],
  [/^titre[ ,.:]+/, "## "],
  [/^case a cocher[ ,.:]+/, "- [ ] "],
  [/^(?:puce|tiret)[ ,.:]+/, "- "],
  [/^citation[ ,.:]+/, "> "],
];

// Un clavier vocal ponctue à sa guise : « Décision. On garde SQLite. Fin de
// décision. » Après le mot-clé, la ponctuation est tolérée ; avant « fin », elle
// sort du contenu ; « fin décision » vaut « fin de décision ».
const SEP = "[ ,.:;!?]+";
const FIN = "[ ,.:;!?]*\\bfin (?:de la |de l'|de l’|du |de |des |d')?";
// La fermeture accepte ce que la reconnaissance entend souvent à la place
// (« fin du gars »), et « fin » tout court en fin de phrase : on ne retient pas
// toujours « fin de l'italique ».
const paire = (mot: string, entendus: string[] = []) =>
  new RegExp(
    `\\b${mot}${SEP}(.+?)(?:${FIN}(?:${[mot, ...entendus].join("|")})s?\\b[.,]?|[ ,.:;!?]+fin[.,!]?\\s*$)`,
  );

const PAIRES: [RegExp, (contenu: string) => string][] = [
  [paire("gras", ["gars", "gra"]), (c) => `**${c}**`],
  [paire("italique", ["italic", "italiques"]), (c) => `_${c}_`],
  [paire("barre", ["barrer", "bar", "barres"]), (c) => `~~${c}~~`],
  [paire("code"), (c) => `\`${c}\``],
];

/** Une adresse dictée : « solo point fr slash aide » → `https://solo.fr/aide`. */
function adresseDictee(mots: string): string {
  let a = normaliser(mots)
    .trim()
    .replace(/[.,;!?]+$/, "")
    .replace(/\s*\bpoint\b\s*/g, ".")
    .replace(/\s*\b(?:slash|barre oblique)\b\s*/g, "/")
    .replace(/\s*\bdeux points\b\s*/g, ":")
    .replace(/\s*\btiret\b\s*/g, "-")
    .replace(/\s+/g, "");
  if (!/^[a-z]+:\/\//.test(a)) a = `https://${a}`;
  return a;
}

/** Les cellules dictées, séparées par des virgules (« virgule » dite ou écrite). */
function cellules(mots: string): string[] {
  return mots
    .replace(/\s+virgule\s+/gi, ",")
    .split(",")
    .map((c) => c.trim().replace(/[.;!?]+$/, ""))
    .filter(Boolean);
}

/** Le contenu capturé par `m` (groupe 1), repris dans le texte d'origine. */
function contenuDe(texte: string, m: RegExpExecArray): string {
  const debut = m.index + m[0].indexOf(m[1]);
  return texte.slice(debut, debut + m[1].length);
}

/** Remplace la correspondance par un bloc sur ses propres lignes. */
function enBloc(texte: string, m: RegExpExecArray, bloc: string, vide = "\n"): string {
  const avant = texte.slice(0, m.index).trimEnd();
  const apres = texte.slice(m.index + m[0].length).trimStart();
  return `${avant}${avant ? vide : ""}${bloc}${apres ? "\n" + apres : ""}`;
}

// Les sauts de ligne dits, et ceux qu'Android écrit lui-même pour « à la
// ligne » : on découpe **avant** d'appliquer les mots-clés, pour que chaque
// ligne commence par les siens (« puce … à la ligne puce … »).
const SAUTS = /[ \t]*\b(?:nouveau paragraphe|nouvelle ligne|retour a la ligne|a la ligne)\b[.,]?[ \t]*|[ \t]*\n[ \t]*/g;

// Effacer en dictant : le mot d'avant, ou ce qui a été dit sur la ligne.
const EFFACER_MOT =
  /\s*\b(?:efface|effacer|supprime|supprimer|enleve|enlever)(?: le)?(?: dernier)? mot\b[.,!]?\s*$/;
const EFFACER_LIGNE =
  /^.*\b(?:efface|effacer|supprime|supprimer|enleve|enlever)(?: toute)? la ligne(?: entiere)?\b[.,!]?\s*$/;

/** La dictée d'un texte qui peut tenir sur plusieurs lignes : découpé à
 *  chaque saut (dit ou écrit), chaque morceau reçoit ses mots-clés, la
 *  numérotation suit d'une ligne à l'autre. */
export function dicterLignes(
  texte: string,
  precedente: string,
  resoudre: ResoudreMention,
  prochain?: ProchainCode,
): string {
  const n = normaliser(texte);
  const morceaux: string[] = [];
  const sauts: string[] = [];
  let debut = 0;
  for (const m of n.matchAll(SAUTS)) {
    morceaux.push(texte.slice(debut, m.index));
    const dit = m[0].trim();
    sauts.push(dit === "" ? (m[0].split("\n").length > 2 ? "\n\n" : "\n") : /paragraphe/.test(dit) ? "\n\n" : "\n");
    debut = m.index + m[0].length;
  }
  morceaux.push(texte.slice(debut));

  let sortie = "";
  let prec = precedente;
  morceaux.forEach((brut, i) => {
    let morceau = i === 0 ? brut : brut.trimStart();
    const nm = normaliser(morceau);
    if (EFFACER_LIGNE.test(nm)) morceau = "";
    else {
      const e = EFFACER_MOT.exec(nm);
      if (e) morceau = morceau.slice(0, e.index).replace(/\S+\s*$/, "");
    }
    const fait = morceau.trim() === "" ? morceau.trim() : dicter(morceau, prec, resoudre, prochain);
    sortie += (i > 0 ? sauts[i - 1] : "") + fait;
    prec = fait.split("\n").pop() ?? "";
  });
  return sortie;
}

/** Applique la dictée à une ligne. `precedente` sert à numéroter. Rend la ligne
 *  telle quelle s'il n'y a rien à faire. */
export function dicter(
  ligne: string,
  precedente: string,
  resoudre: ResoudreMention,
  prochain?: ProchainCode,
): string {
  let texte = ligne;
  for (let passe = 0; passe < 8; passe++) {
    const suivant = unePasse(texte, precedente, resoudre, prochain);
    if (suivant === texte) break;
    texte = suivant;
  }
  return texte;
}

function unePasse(texte: string, precedente: string, resoudre: ResoudreMention, prochain?: ProchainCode): string {
  const n = normaliser(texte);
  const identifier = (bloc: string, type: string) => (prochain ? avecCode(bloc, prochain(type, texte)) : bloc);

  // Retours à la ligne : on retire l'espace qui précède et celui qui suit.
  let m = /\s*\b(?:nouveau paragraphe)\b[.,]?\s*/.exec(n);
  if (m) return texte.slice(0, m.index) + "\n\n" + texte.slice(m.index + m[0].length);
  m = /\s*\b(?:nouvelle ligne|retour a la ligne|a la ligne)\b[.,]?\s*/.exec(n);
  if (m) return texte.slice(0, m.index) + "\n" + texte.slice(m.index + m[0].length);
  // « espace » en fin de phrase : une espace (au milieu, c'est un mot — « un
  // espace de travail »).
  m = /\s*\bespace[.,!]?\s*$/.exec(n);
  if (m && m.index > 0) return texte.slice(0, m.index) + " ";

  // Préfixes de ligne : seulement en tête (après une éventuelle indentation).
  const indent = /^\s*/.exec(texte)?.[0] ?? "";
  const reste = n.slice(indent.length);
  for (const [motif, prefixe] of DEBUTS) {
    const d = motif.exec(reste);
    if (d) return indent + prefixe + texte.slice(indent.length + d[0].length);
  }
  const num = /^(?:numero|numerote)[ ,.:]+/.exec(reste);
  if (num) {
    const avant = /^\s*(\d+)\. /.exec(precedente);
    const rang = avant ? Number(avant[1]) + 1 : 1;
    return `${indent}${rang}. ${texte.slice(indent.length + num[0].length)}`;
  }

  // Enveloppes : « gras … fin du gras ».
  for (const [motif, faire] of PAIRES) {
    const p = motif.exec(n);
    if (p) {
      const debut = p.index + p[0].indexOf(p[1]);
      const contenu = texte.slice(debut, debut + p[1].length);
      return texte.slice(0, p.index) + faire(contenu) + texte.slice(p.index + p[0].length);
    }
  }

  // Mention : retrouvée par son code ou son titre ; introuvable, elle reste
  // dictée telle quelle entre crochets — visible, et corrigeable.
  const men = paire("mention").exec(n);
  if (men) {
    const mots = contenuDe(texte, men).replace(/[.,;:!?]+$/, "");
    const code = resoudre(mots) ?? mots.trim().toLowerCase().replace(/\s+/g, "-");
    return texte.slice(0, men.index) + `[[${code}]]` + texte.slice(men.index + men[0].length);
  }

  // Lien : « lien la doc vers solo point fr fin du lien ».
  const li = paire("lien").exec(n);
  if (li) {
    const contenu = contenuDe(texte, li);
    const v = / vers /.exec(normaliser(contenu));
    const libelle = (v ? contenu.slice(0, v.index) : contenu).trim().replace(/[.,]+$/, "");
    const cible = adresseDictee(v ? contenu.slice(v.index + v[0].length) : contenu);
    return texte.slice(0, li.index) + `[${libelle}](${cible})` + texte.slice(li.index + li[0].length);
  }

  // Commande : un bloc à lancer dans un terminal, sur ses propres lignes. Un
  // clavier vocal met une majuscule en tête : une commande n'en a pas.
  const cmd = paire("commande").exec(n);
  if (cmd) {
    const c = contenuDe(texte, cmd).trim().replace(/[.]+$/, "");
    return enBloc(texte, cmd, "```bash\n" + c.charAt(0).toLowerCase() + c.slice(1) + "\n```");
  }

  // Tableau : un composant de Solo, les colonnes dictées en en-tête, sans
  // ligne — « rangée … » les ajoute, même de loin grâce à son identifiant.
  const tab = paire("tableau").exec(n);
  if (tab) {
    const cols = cellules(contenuDe(texte, tab));
    if (cols.length > 0) {
      const entetes = `[${cols.map((c) => JSON.stringify(c)).join(", ")}]`;
      const tableau = identifier(`::: tableau\n---\nentetes: ${entetes}\nlignes: []\n---\n:::`, "tableau");
      return enBloc(texte, tab, tableau);
    }
  }

  // Rangée : une ligne de plus, juste sous un tableau.
  const ran = new RegExp(`^\\s*rangee${SEP}(.+)$`).exec(n);
  if (ran && /^\s*\|/.test(precedente)) {
    const cols = cellules(contenuDe(texte, ran));
    if (cols.length > 0) return `| ${cols.join(" | ")} |`;
  }

  // Décision : un bloc entier.
  const dec = paire("decision").exec(n);
  if (dec) return enBloc(texte, dec, identifier(`::: decision\n${contenuDe(texte, dec).trim()}\n:::`, "decision"));
  return texte;
}

const NOMBRES: Record<string, string> = {
  zero: "0",
  un: "1",
  une: "1",
  deux: "2",
  trois: "3",
  quatre: "4",
  cinq: "5",
  six: "6",
  sept: "7",
  huit: "8",
  neuf: "9",
  dix: "10",
};

/** Les lettres telles qu'on les prononce, et telles que la reconnaissance
 *  les écrit souvent (« esse té ixe » pour s t x). */
const LETTRES: Record<string, string> = {
  be: "b",
  ce: "c",
  se: "c",
  de: "d",
  effe: "f",
  ge: "g",
  ache: "h",
  ji: "j",
  ka: "k",
  elle: "l",
  emme: "m",
  enne: "n",
  pe: "p",
  cu: "q",
  erre: "r",
  esse: "s",
  es: "s",
  est: "s",
  te: "t",
  the: "t",
  ve: "v",
  ixe: "x",
  ix: "x",
  iks: "x",
  ics: "x",
  zede: "z",
};

/** Un identifiant dicté, compacté : « S T X un », « STX 1 », « stx1. » → `stx1`. */
export function idDicte(mots: string): string {
  return normaliser(mots)
    .split(/[\s.,;:!?'’-]+/)
    .map((m) => NOMBRES[m] ?? LETTRES[m] ?? m)
    .join("")
    .replace(/[^a-z0-9]/g, "");
}

const RANGS: Record<string, number> = {
  premier: 1,
  premiere: 1,
  deuxieme: 2,
  second: 2,
  seconde: 2,
  troisieme: 3,
  quatrieme: 4,
  cinquieme: 5,
};

const NOMS_TYPES: Record<string, string> = {
  tableau: "tableau",
  tableaux: "tableau",
  table: "tableau",
  decision: "decision",
  decisions: "decision",
  diagramme: "diagramme",
  schema: "diagramme",
  carte: "carte",
  titre: "titre",
};

/** Distance d'édition avec inversion de deux lettres voisines (Damerau,
 *  version restreinte) : « tsx1 » est à 1 de « stx1 ». */
function distance(a: string, b: string): number {
  const d: number[][] = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array<number>(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      const cout = a[i - 1] === b[j - 1] ? 0 : 1;
      d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cout);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d[i][j] = Math.min(d[i][j], d[i - 2][j - 2] + 1);
    }
  }
  return d[a.length][b.length];
}

/** Les mots qui ne désignent rien : « le contenu de la décision 2 ». */
const VIDES = new Set(["le", "la", "les", "l", "un", "une", "du", "de", "des", "d", "au", "aux", "a", "numero", "n", "no", "contenu", "texte", "bloc", "ce", "cette"]);

/** Le bloc désigné, hors de la ligne dictée : par son identifiant (« stx1 »,
 *  « s t x un »), ou par son genre et son rang (« le tableau », « la décision
 *  2 », « le dernier tableau »). Sans rang, le plus proche au-dessus de la
 *  ligne, sinon le premier en dessous. Personne n'a à retenir un identifiant. */
export function designer(doc: string, mots: string, ligneDe: number, ligneA: number): BlocRepere | null {
  const hors = (b: BlocRepere) => b.a < ligneDe || b.de > ligneA;
  const id = idDicte(mots);
  const parCode = blocParCode(doc, id);
  if (parCode) return hors(parCode) ? parCode : null;
  // Un début d'identifiant avalé par la reconnaissance (« tx1 » pour stx1) :
  // accepté seulement s'il ne désigne qu'un bloc — « x1 » en désigne plusieurs.
  if (id.length >= 2 && /[a-z]/.test(id) && /\d$/.test(id)) {
    const finissent = trouverBlocs(doc).filter((b) => codeDuBloc(b.texte)?.toLowerCase().endsWith(id));
    if (finissent.length === 1) return hors(finissent[0]) ? finissent[0] : null;
    // À une faute près — une lettre changée, ajoutée, oubliée ou deux lettres
    // inversées (« tsx1 ») — et seulement si un seul bloc est aussi proche.
    if (id.length >= 3) {
      const proches = trouverBlocs(doc).filter((b) => {
        const c = codeDuBloc(b.texte)?.toLowerCase();
        // Le numéro, lui, doit être exact : stx9 n'est pas stx1 mal entendu.
        const numero = (x: string) => /\d+$/.exec(x)?.[0];
        return c != null && c.length >= 3 && numero(c) === numero(id) && distance(c, id) <= 1;
      });
      if (proches.length === 1) return hors(proches[0]) ? proches[0] : null;
    }
  }

  const jetons = normaliser(mots)
    .split(/[\s.,;:!?'’-]+/)
    .filter((m) => m && !VIDES.has(m));
  const type = jetons.map((m) => NOMS_TYPES[m]).find(Boolean);
  if (!type) return null;
  const autres = jetons.filter((m) => !NOMS_TYPES[m]);
  // Rien d'autre que le genre, un rang ou « dernier » : sinon ce n'est pas une
  // désignation (« ajoute X au tableau de bord » reste du texte).
  // « tableau 2 », « tableau deux », « deuxième tableau », et « tableau X1 »
  // (un identifiant mal entendu dont seul le numéro est sûr).
  const rangDe = (m: string) => RANGS[m] ?? Number(NOMBRES[m] ?? /^[a-z]{0,4}(\d+)$/.exec(m)?.[1] ?? m);
  const rangDit = autres.map(rangDe).find((r) => Number.isInteger(r) && r > 0);
  const dernier = autres.some((m) => m === "dernier" || m === "derniere" || m === "precedent" || m === "precedente");
  if (autres.length > 1 || (autres.length === 1 && rangDit === undefined && !dernier)) return null;

  const candidats = trouverBlocs(doc).filter((b) => b.type === type && hors(b));
  if (candidats.length === 0) return null;
  if (rangDit !== undefined) {
    // « tableau 2 » : d'abord celui qui porte ce numéro (stx2, son étiquette),
    // sinon le 2ᵉ tableau du document.
    const numerote = blocParCode(doc, `${prefixeDe(type)}${rangDit}`);
    if (numerote && numerote.type === type) return hors(numerote) ? numerote : null;
    const tous = trouverBlocs(doc).filter((b) => b.type === type);
    const b = tous[rangDit - 1];
    return b && hors(b) ? b : null;
  }
  if (dernier) return candidats[candidats.length - 1];
  return candidats.filter((b) => b.a < ligneDe).pop() ?? candidats[0];
}

/** Les mots qui relient un contenu à sa cible : « ajoute X **dans** stx1 »,
 *  « **au** tableau », « **à la** décision 2 ». */
const LIAISON = /[ ,]+(?:dans|au|aux|a la|a l'|a l’|sur|pour)[ ,]+/g;

/** « ajoute … » : contenu et cible, la coupure essayée **de la droite** —
 *  « ajoute rendez-vous au cinéma dans sdx1 » vise sdx1, et « au cinéma » reste
 *  du contenu. */
function scinder(
  n: string,
  ligne: string,
  debut: number,
  viser: (mots: string) => BlocRepere | null,
): { bloc: BlocRepere; contenu: string } | null {
  const reste = n.slice(debut);
  const coupures = [...reste.matchAll(LIAISON)];
  for (let i = coupures.length - 1; i >= 0; i--) {
    const c = coupures[i];
    const bloc = viser(ligne.slice(debut + c.index + c[0].length));
    if (bloc) return { bloc, contenu: ligne.slice(debut, debut + c.index).trim() };
  }
  return null;
}

/** « une ligne a, b » : pour un tableau, ce qu'on ajoute est une ligne — le dire
 *  ne fait pas partie du contenu. */
function sansMotLigne(contenu: string): string {
  const m = /^(?:une |la |cette )?(?:ligne|rangee)s?[ ,.:;]+/.exec(normaliser(contenu));
  return m ? contenu.slice(m[0].length) : contenu;
}

/** Les commandes qui agissent sur un **bloc désigné**, où que soit le curseur :
 *  la ligne dictée disparaît, le bloc change. Rend les changements du document,
 *  ou `null` si la ligne n'en est pas une (ou vise un bloc introuvable : elle
 *  reste écrite, visible et corrigeable). */
export function commandeDocument(doc: string, ligneDe: number, ligneA: number): Modif[] | null {
  const ligne = doc.slice(ligneDe, ligneA);
  const n = normaliser(ligne).replace(/[.!?]+\s*$/, "");
  const effacer: Modif = { from: ligneDe, to: ligneA, insert: "" };
  const viser = (mots: string) => designer(doc, mots, ligneDe, ligneA);
  const avec = (m: Modif | null) => (m ? [m, effacer] : null);
  const dernierTableau = () =>
    trouverBlocs(doc)
      .filter((x) => x.type === "tableau" && x.a < ligneDe)
      .pop() ?? null;

  // « ajoute … [dans|au|à la] <bloc> » — le verbe pour tout : une ligne dans un
  // tableau, une ligne de texte ailleurs. « ajoute une ligne a, b » sans cible
  // vise le dernier tableau au-dessus.
  let m = /^\s*(?:ajoute|ajouter|ajoutez|rajoute|insere|inserer)[ ,.:;]+/.exec(n);
  if (m) {
    const debut = m[0].length;
    const s = scinder(n, ligne, debut, viser);
    if (s) {
      const contenu = s.bloc.type === "tableau" ? sansMotLigne(s.contenu) : s.contenu;
      return avec(s.bloc.type === "tableau" ? ajouterRangee(s.bloc, cellules(contenu)) : ajouterAuCorps(s.bloc, contenu));
    }
    const contenu = ligne.slice(debut);
    if (sansMotLigne(contenu) !== contenu) {
      const b = dernierTableau();
      return b ? avec(ajouterRangee(b, cellules(sansMotLigne(contenu)))) : null;
    }
    return null;
  }

  // « rangée a, b, c [dans stx1] » — l'ancien mot, gardé.
  m = /^\s*(?:rangee|range|ranger)[ ,.:;]+/.exec(n);
  if (m) {
    const s = scinder(n, ligne, m[0].length, viser);
    if (s) return s.bloc.type === "tableau" ? avec(ajouterRangee(s.bloc, cellules(s.contenu))) : null;
    // Sans cible : juste sous un tableau markdown, c'est la règle de ligne ;
    // sinon le dernier tableau de Solo au-dessus du curseur.
    const avant = doc.slice(0, Math.max(0, ligneDe - 1));
    if (/^\s*\|/.test(avant.slice(avant.lastIndexOf("\n") + 1))) return null;
    const b = dernierTableau();
    return b ? avec(ajouterRangee(b, cellules(ligne.slice(m[0].length)))) : null;
  }

  // « remplace <bloc> par … »
  m = /^\s*(?:remplace|remplacer|remplacez)[ ,]+/.exec(n);
  if (m) {
    const debut = m[0].length;
    for (const p of n.slice(debut).matchAll(/[ ,]+par[ ,.:;]+/g)) {
      const b = viser(ligne.slice(debut, debut + p.index));
      if (b) return avec(remplacerCorps(b, ligne.slice(debut + p.index + p[0].length).trim()));
    }
    return null;
  }

  // « supprime <bloc> »
  m = /^\s*(?:supprime|supprimer|supprimez|efface|effacer|effacez|retire|retirer)[ ,]+/.exec(n);
  if (m) {
    const b = viser(ligne.slice(m[0].length));
    return b ? [supprimerBloc(doc, b), effacer] : null;
  }
  return null;
}

/** Une résolution de mention à partir des cibles du projet : le code dicté
 *  (« solo ux mobile » → `solo-ux-mobile`), sinon le titre. */
export function resolveurMentions(cibles: Iterable<{ code: string; titre: string | null }>): ResoudreMention {
  const liste = [...cibles];
  return (mots) => {
    const n = normaliser(mots).trim().replace(/[.,;:!?]+$/, "");
    const enCode = n.replace(/\s+/g, "-");
    const parCode = liste.find((c) => normaliser(c.code) === enCode);
    if (parCode) return parCode.code;
    const parTitre = liste.find((c) => c.titre && normaliser(c.titre) === n);
    return parTitre?.code ?? null;
  };
}

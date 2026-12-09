// La voix par la reconnaissance d'Android : elle propose jusqu'à cinq
// transcriptions d'une phrase, et c'est ici qu'on choisit celle qui a un sens
// **dans ce document** — la plus probable à l'oreille n'est pas la bonne si
// elle vise un bloc qui n'existe pas.
//
// Pur et déterministe : des propositions et un document entrent, un plan sort.
// Aucun modèle, aucune IA : un score fait d'une grammaire (les commandes de
// `dictee.ts`) et du vocabulaire de la note (ses identifiants de blocs, ses
// mentions).

import { codeDuBloc, codesDuTexte, trouverBlocs, type Modif } from "./blocs";
import { commandeDocument, dicter, idDicte, type ResoudreMention } from "./dictee";

export interface Hypothese {
  texte: string;
  /** De 0 à 1 ; négative quand le moteur ne la donne pas. */
  confiance: number;
}

/** Écriture : on dicte du texte, les mots-clés de mise en forme s'appliquent,
 *  une commande sur un bloc demande « Solo » devant. Commande : chaque phrase
 *  est une commande, et ce qui n'en est pas une n'est jamais écrit. */
export type ModeVoix = "ecriture" | "commande";

export type Controle = "annuler" | "retablir" | "confirmer" | "refuser" | "arreter" | "effacerMot" | "effacerLigne";

export type Plan =
  | { genre: "controle"; action: Controle; entendu: string; /** Mots à effacer. */ nombre?: number }
  | {
      genre: "commande";
      entendu: string;
      modifs: Modif[];
      /** Supprimer ou remplacer : on demande d'abord. */
      destructif: boolean;
      resume: string;
    }
  | { genre: "texte"; entendu: string; texte: string }
  | { genre: "incompris"; entendu: string };

/** Le mot qui fait d'une phrase une commande, en mode écriture. */
export const DECLENCHEUR = "solo";

/** L'aide propre à la reconnaissance d'Android (les mots-clés de mise en forme
 *  sont ceux de `AIDE_DICTEE`). */
export const AIDE_VOIX: { dire: string; fait: string }[] = [
  { dire: "ajoute 3, 4 au tableau", fait: "une commande dite seule s'applique, en écriture aussi" },
  { dire: "Solo …", fait: "force la lecture en commande" },
  { dire: "annule / rétablis", fait: "défait ou refait le dernier changement" },
  { dire: "oui / non", fait: "confirme ou abandonne une suppression, un remplacement" },
  { dire: "efface le mot", fait: "efface le mot d'avant (« efface les 3 derniers mots »)" },
  { dire: "efface la ligne", fait: "efface la ligne (celle d'avant si la ligne est vide)" },
  { dire: "stop", fait: "arrête l'écoute" },
];

/** Un caractère sans accent ni majuscule. */
function normaliser(s: string): string {
  return s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
}

/** La phrase réduite à ses mots, pour reconnaître un contrôle dit seul. */
function mots(s: string): string {
  return normaliser(s)
    .replace(/[.,;:!?'’"]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

const CONTROLES: [RegExp, Controle][] = [
  [/^(?:annule|annuler|annulez|defais)$/, "annuler"],
  [/^(?:retablis|retablir|retablissez|refais)$/, "retablir"],
  [/^(?:stop|arrete|arreter|arrete l ecoute|fin de la dictee|fin de dictee)$/, "arreter"],
  [/^(?:oui|confirme|confirmer|vas y|d accord|ok)$/, "confirmer"],
  [/^(?:non|annule ca|laisse tomber|abandonne)$/, "refuser"],
  [/^(?:efface|effacer|supprime|supprimer|enleve|enlever|retire)(?: le)?(?: dernier)? mot$/, "effacerMot"],
  [/^(?:efface|effacer|supprime|supprimer|enleve|enlever|retire)(?: toute)? la(?: derniere)? ligne(?: entiere)?$/, "effacerLigne"],
];

/** « efface les trois derniers mots » */
const EFFACER_MOTS = /^(?:efface|effacer|supprime|supprimer|enleve|enlever|retire) les (\S+) derniers mots$/;
const COMPTES: Record<string, number> = { deux: 2, trois: 3, quatre: 4, cinq: 5, six: 6, sept: 7, huit: 8, neuf: 9, dix: 10 };

/** Les identifiants de blocs dits en morceaux (« S T X un », « stx 1 »)
 *  recollés — **seulement** s'ils existent dans le document : on ne fabrique
 *  pas un identifiant à partir de deux mots ordinaires. */
export function compacterIds(texte: string, codes: Set<string>): string {
  if (codes.size === 0) return texte;
  // Mots et séparateurs alternés : on rend les séparateurs tels quels — un
  // retour à la ligne qu'Android a écrit pour « à la ligne » le reste.
  const morceaux = texte.split(/(\s+)/);
  const sortie: string[] = [];
  for (let i = 0; i < morceaux.length; ) {
    let pris = 0;
    // Le plus long d'abord : « s t x 1 0 » avant « s t x 1 ». Un identifiant ne
    // se recolle pas par-dessus un retour à la ligne.
    for (let n = Math.min(6, Math.ceil((morceaux.length - i) / 2)); n >= 1; n--) {
      const fenetre = morceaux.slice(i, i + 2 * n - 1);
      if (fenetre.some((m, k) => k % 2 === 1 && m.includes("\n"))) continue;
      const id = idDicte(fenetre.filter((_, k) => k % 2 === 0).join(" "));
      if (codes.has(id)) {
        const fin = /[.,;:!?]+$/.exec(fenetre[fenetre.length - 1])?.[0] ?? "";
        sortie.push(id + fin);
        pris = 2 * n - 1;
        break;
      }
    }
    if (pris === 0) {
      sortie.push(morceaux[i]);
      pris = 1;
    }
    i += pris;
  }
  return sortie.join("");
}

const VERBE_BLOC =
  /^(?:rangee|range|ranger|ajoute|ajouter|ajoutez|rajoute|insere|inserer|remplace|remplacer|remplacez|supprime|supprimer|supprimez|efface|effacer|effacez|retire|retirer)\b/;
const DESTRUCTIF = /^(?:remplace|remplacer|remplacez|supprime|supprimer|supprimez|efface|effacer|effacez|retire|retirer)\b/;

/** Retire « Solo » en tête, s'il y est. */
function sansDeclencheur(texte: string): string | null {
  const m = new RegExp(`^\\s*${DECLENCHEUR}\\b[\\s,.:;!?]*`, "i").exec(normaliser(texte));
  return m ? texte.slice(m[0].length) : null;
}

/** Ce que ferait la phrase comme commande sur un bloc, en la posant sur une
 *  ligne à elle juste après celle du curseur (comme si on l'avait dictée là).
 *  Les positions rendues valent dans le document **réel**. */
function commeCommande(doc: string, curseur: number, phrase: string): Modif[] | null {
  const finLigne = doc.indexOf("\n", curseur) < 0 ? doc.length : doc.indexOf("\n", curseur);
  const ligne = phrase.replace(/\n/g, " ").trim();
  const simule = `${doc.slice(0, finLigne)}\n${ligne}${doc.slice(finLigne)}`;
  const de = finLigne + 1;
  const a = de + ligne.length;
  const modifs = commandeDocument(simule, de, a);
  if (!modifs) return null;
  const decale = ligne.length + 1;
  const ramener = (p: number) => (p <= finLigne ? p : p >= a ? p - decale : finLigne);
  return modifs
    .filter((m) => !(m.from === de && m.to === a && m.insert === ""))
    .map((m) => ({ from: ramener(m.from), to: ramener(m.to), insert: m.insert }));
}

const GENRES: Record<string, string> = {
  tableau: "le tableau",
  decision: "la décision",
  diagramme: "le diagramme",
  carte: "la carte",
  titre: "le titre",
};

/** Ce que fait la commande, en nommant le bloc qu'elle touche : la question
 *  de confirmation dit **lequel** on va supprimer. */
function resumer(phrase: string, doc: string, modifs: Modif[]): string {
  const n = mots(phrase);
  const touche = modifs[0];
  const bloc = touche ? trouverBlocs(doc).find((b) => touche.from <= b.a && touche.to >= b.de) : undefined;
  const code = bloc ? codeDuBloc(bloc.texte) : null;
  const nom = bloc ? `${GENRES[bloc.type] ?? `le bloc ${bloc.type}`}${code ? ` ${code}` : ""}` : "le bloc";
  if (/^(?:supprime|supprimer|supprimez|efface|effacer|effacez|retire|retirer)\b/.test(n)) return `Supprimer ${nom}`;
  if (/^(?:remplace|remplacer|remplacez)\b/.test(n)) return `Remplacer le contenu de ${nom}`;
  return bloc?.type === "tableau" ? `Ligne ajoutée ${nom.replace(/^le /, "au ")}` : `Ajouté dans ${nom}`;
}

/** La ligne entière lue comme une commande : une pause coupe souvent une
 *  commande en plusieurs phrases (« ajoute Burkina Faso » · « , bf1 dans le
 *  tableau 1 »), qu'aucune ne forme seule. Elle se lit une fois la ligne
 *  reconstituée. */
export function commandeDeLigne(doc: string, de: number, a: number): Extract<Plan, { genre: "commande" }> | null {
  const ligne = doc.slice(de, a);
  const modifs = commandeDocument(doc, de, a);
  if (!modifs) return null;
  return {
    genre: "commande",
    entendu: ligne.trim(),
    modifs,
    destructif: DESTRUCTIF.test(mots(ligne)),
    resume: resumer(ligne, doc, modifs),
  };
}

interface Candidat {
  plan: Plan;
  score: number;
}

/** Le score d'une proposition : sa confiance (ou son rang, si le moteur n'en
 *  donne pas), plus ce que la grammaire et le document en reconnaissent. */
function evaluer(
  h: Hypothese,
  rang: number,
  doc: string,
  curseur: number,
  mode: ModeVoix,
  codes: Set<string>,
  resoudre: ResoudreMention,
  attente: boolean,
): Candidat {
  // Les espaces autour partent, pas les retours à la ligne : « à la ligne »
  // dit seul, Android l'écrit souvent en simple retour à la ligne.
  const brut = h.texte.replace(/^[ \t]+|[ \t]+$/g, "");
  const prior = h.confiance >= 0 ? h.confiance : Math.max(0, 1 - 0.15 * rang);
  const texte = compacterIds(brut, codes);
  const n = mots(texte);
  const idsConnus = n.split(" ").filter((m) => codes.has(m)).length;
  const bonusIds = Math.min(1, idsConnus * 0.5);

  if (/^(?:a )?(?:la )?ligne$/.test(n)) return { plan: { genre: "texte", entendu: brut, texte: "\n" }, score: prior + 1 };
  const compte = EFFACER_MOTS.exec(n);
  if (compte) {
    const nombre = Number(compte[1]) || COMPTES[compte[1]] || 0;
    if (nombre > 0) return { plan: { genre: "controle", action: "effacerMot", entendu: brut, nombre }, score: prior + 2 };
  }
  for (const [motif, action] of CONTROLES) {
    // « oui », « non » : des contrôles seulement quand une question attend.
    const reponse = action === "confirmer" || action === "refuser";
    if (reponse && !attente) continue;
    if (motif.test(n)) return { plan: { genre: "controle", action, entendu: brut }, score: prior + 2 };
  }

  // Une phrase qui se lit entière comme une commande sur un bloc **qui
  // existe** est une commande, dans les deux modes : « ajoute 3, 4 au tableau ».
  // Le risque d'une suppression au milieu d'une phrase est tenu par la
  // confirmation. « Solo » devant force la lecture en commande.
  const apresSolo = sansDeclencheur(texte);
  const phrase = apresSolo ?? texte;
  const modifs = commeCommande(doc, curseur, phrase);
  const enCommande = mode === "commande" || apresSolo !== null || modifs !== null;
  if (enCommande) {
    if (modifs) {
      return {
        plan: {
          genre: "commande",
          entendu: brut,
          modifs,
          destructif: DESTRUCTIF.test(mots(phrase)),
          resume: resumer(phrase, doc, modifs),
        },
        score: prior + 3 + bonusIds,
      };
    }
    // Un verbe de commande qui vise un bloc inconnu : sans doute un mot mal
    // entendu — une autre proposition fera mieux.
    return { plan: { genre: "incompris", entendu: brut }, score: prior - (VERBE_BLOC.test(mots(phrase)) ? 1 : 0.5) };
  }

  // Écriture : une proposition dont les mots-clés de mise en forme se
  // referment et dont les mentions se retrouvent est plus vraisemblable.
  let bonus = bonusIds;
  if (dicter(texte, "", resoudre) !== texte) bonus += 1;
  const mention = /\bmention\b(.+?)\bfin\b/.exec(n);
  if (mention && resoudre(mention[1].trim())) bonus += 0.5;
  return { plan: { genre: "texte", entendu: brut, texte }, score: prior + bonus };
}

/** La décision pour une phrase entendue : la meilleure proposition, et ce
 *  qu'elle fait. À score égal, l'ordre du moteur départage. */
export function planifier(
  hypotheses: Hypothese[],
  doc: string,
  curseur: number,
  mode: ModeVoix,
  resoudre: ResoudreMention,
  attente = false,
): Plan | null {
  const codes = codesDuTexte(doc);
  let meilleur: Candidat | null = null;
  hypotheses.forEach((h, rang) => {
    if (!/\S|\n/.test(h.texte)) return;
    const c = evaluer(h, rang, doc, curseur, mode, codes, resoudre, attente);
    if (!meilleur || c.score > meilleur.score) meilleur = c;
  });
  return (meilleur as Candidat | null)?.plan ?? null;
}

/** Les mots vers lesquels pousser la reconnaissance (Android 13 et plus) : les
 *  mots des commandes, les identifiants des blocs de la note, sous leurs deux
 *  formes (« stx1 », « stx 1 »), et les mentions du projet. Borné : un trop
 *  long vocabulaire ne biaise plus rien. */
export function vocabulaire(doc: string, mentions: Iterable<{ code: string; titre: string | null }>): string[] {
  const liste = new Set<string>([
    "Solo",
    "rangée",
    "ajoute",
    "remplace",
    "supprime",
    "dans",
    "fin de",
    "fin du",
    "décision",
    "tableau",
    "mention",
    "gras",
    "italique",
    "barré",
    "titre",
    "sous-titre",
    "puce",
    "numéro",
    "citation",
    "case à cocher",
    "nouvelle ligne",
    "nouveau paragraphe",
    "annule",
    "rétablis",
  ]);
  for (const code of codesDuTexte(doc)) {
    liste.add(code);
    liste.add(code.replace(/(\d+)$/, " $1"));
  }
  for (const m of mentions) {
    if (liste.size >= 90) break;
    liste.add(m.code.replace(/[-_]+/g, " "));
    if (m.titre && m.titre.length <= 40) liste.add(m.titre);
  }
  return [...liste].slice(0, 100);
}

// Les gestes de mise en forme de l'éditeur, sur la sélection ou la ligne du
// curseur. Une seule implémentation pour la barre d'outils (pensée pour le
// doigt), les raccourcis clavier et la dictée.

import { EditorSelection, type ChangeSpec } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";

export type Enveloppe = "gras" | "italique" | "barre" | "code";
export type Prefixe = "titre1" | "titre2" | "titre3" | "puce" | "numero" | "tache" | "citation";

const MARQUES: Record<Enveloppe, string> = { gras: "**", italique: "_", barre: "~~", code: "`" };
const PREFIXES: Record<Prefixe, string> = {
  titre1: "# ",
  titre2: "## ",
  titre3: "### ",
  puce: "- ",
  numero: "1. ",
  tache: "- [ ] ",
  citation: "> ",
};
/** Ce qui peut déjà commencer une ligne, et qu'un nouveau préfixe remplace. */
const PREFIXE_EXISTANT = /^(#{1,6} |- \[[ x]\] |[-*+] |\d+\. |> )/;

/** Entoure la sélection de la marque, ou l'en retire si elle y est déjà. Sans
 *  sélection, pose les deux marques et place le curseur entre elles. */
export function envelopper(vue: EditorView, quoi: Enveloppe): boolean {
  const m = MARQUES[quoi];
  const { state } = vue;
  const tr = state.changeByRange((r) => {
    const avant = state.sliceDoc(r.from - m.length, r.from);
    const apres = state.sliceDoc(r.to, r.to + m.length);
    if (avant === m && apres === m) {
      return {
        changes: [
          { from: r.from - m.length, to: r.from },
          { from: r.to, to: r.to + m.length },
        ],
        range: EditorSelection.range(r.from - m.length, r.to - m.length),
      };
    }
    const texte = state.sliceDoc(r.from, r.to);
    if (texte.startsWith(m) && texte.endsWith(m) && texte.length >= 2 * m.length) {
      return {
        changes: { from: r.from, to: r.to, insert: texte.slice(m.length, texte.length - m.length) },
        range: EditorSelection.range(r.from, r.to - 2 * m.length),
      };
    }
    return {
      changes: [
        { from: r.from, insert: m },
        { from: r.to, insert: m },
      ],
      range: EditorSelection.range(r.from + m.length, r.to + m.length),
    };
  });
  vue.dispatch(tr, { userEvent: "input.format" });
  vue.focus();
  return true;
}

/** Pose un préfixe de ligne (titre, puce, case…) sur chaque ligne touchée par
 *  la sélection ; le retire s'il y est déjà ; remplace un autre préfixe. */
export function prefixer(vue: EditorView, quoi: Prefixe): boolean {
  const p = PREFIXES[quoi];
  const { state } = vue;
  const changes: ChangeSpec[] = [];
  const vues = new Set<number>();
  for (const r of state.selection.ranges) {
    for (let n = state.doc.lineAt(r.from).number; n <= state.doc.lineAt(r.to).number; n++) {
      if (vues.has(n)) continue;
      vues.add(n);
      const ligne = state.doc.line(n);
      const existant = PREFIXE_EXISTANT.exec(ligne.text)?.[0] ?? "";
      const insert = existant === p ? "" : p;
      changes.push({ from: ligne.from, to: ligne.from + existant.length, insert });
    }
  }
  vue.dispatch({ changes, userEvent: "input.format" });
  vue.focus();
  return true;
}

/** `[texte](url)` : la sélection devient le texte du lien, le curseur se place
 *  sur l'adresse à écrire. */
export function lien(vue: EditorView): boolean {
  const r = vue.state.selection.main;
  const texte = vue.state.sliceDoc(r.from, r.to) || "texte";
  const insert = `[${texte}](https://)`;
  const debutUrl = r.from + texte.length + 3;
  vue.dispatch({
    changes: { from: r.from, to: r.to, insert },
    selection: EditorSelection.range(debutUrl, debutUrl + 8),
    userEvent: "input.format",
  });
  vue.focus();
  return true;
}

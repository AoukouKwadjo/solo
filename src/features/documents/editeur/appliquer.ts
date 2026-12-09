import type { EditorView } from "@codemirror/view";

import { prochainCode } from "./blocs";
import { commandeDocument, dicterLignes, type ResoudreMention } from "./dictee";

/** La dictée s'applique à la ligne du curseur, quand on écrit à sa fin (c'est
 *  ainsi qu'un clavier vocal ajoute le texte ; une espace laissée après compte
 *  pour rien). Une commande qui vise un bloc par son identifiant (« rangée a, b
 *  dans stx1 ») change ce bloc où qu'il soit, et la ligne dictée disparaît —
 *  sauf si `commandes` est faux : la reconnaissance d'Android, en écriture,
 *  ne les accepte que précédées de « Solo » (`voix.ts`). */
export function appliquerDictee(vue: EditorView, resoudre: ResoudreMention, commandes = true): void {
  const { state } = vue;
  const curseur = state.selection.main;
  if (!curseur.empty) return;
  const ligne = state.doc.lineAt(curseur.head);
  if (state.doc.sliceString(curseur.head, ligne.to).trim() !== "") return;
  const doc = state.doc.toString();
  const commande = commandes ? commandeDocument(doc, ligne.from, ligne.to) : null;
  if (commande) {
    vue.dispatch({ changes: commande, userEvent: "input.dictee" });
    return;
  }
  const precedente = ligne.number > 1 ? state.doc.line(ligne.number - 1).text : "";
  const nouveau = dicterLignes(ligne.text, precedente, resoudre, (type, enCours) => prochainCode(type, doc, enCours));
  if (nouveau === ligne.text) return;
  vue.dispatch({
    changes: { from: ligne.from, to: ligne.to, insert: nouveau },
    selection: { anchor: ligne.from + nouveau.length },
    userEvent: "input.dictee",
  });
}

import { useEffect, useRef } from "react";
import { createRoot, type Root } from "react-dom/client";
import { EditorState, Facet, StateEffect, StateField, type Extension, type Range } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  WidgetType,
  keymap,
  placeholder as placeholderCm,
  type DecorationSet,
} from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import {
  autocompletion,
  closeBrackets,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import { tags } from "@lezer/highlight";

import type { CibleMention } from "../../../types";
import { Mention } from "../../mentions/Mention";
import { MOTIF_MENTION } from "../../mentions/mentions";
import { ContexteNavigation, type NavigationProjet } from "../../mentions/navigation";
import { ApercuBloc } from "./ApercuBloc";
import { avecCode, codeDuBloc, COMPOSANTS, prochainCode, trouverBlocs } from "./blocs";
import { appliquerDictee } from "./appliquer";
import { resolveurMentions } from "./dictee";
import { envelopper, lien, prefixer } from "./mise-en-forme";

// L'éditeur des notes : du markdown qu'on tape, et qui **se compile sous les
// yeux**. Dès que le curseur quitte un bloc `:::`, le bloc est remplacé par son
// composant Solo (le même rendu que les pages) ; un clic le rouvre en texte.
// Une mention `[[code]]` devient une pastille cliquable. Le fichier, lui, reste
// exactement la syntaxe de connaissance : l'aperçu ne réécrit jamais rien.

/** Le projet et la navigation, pour les composants rendus dans l'éditeur (ils
 *  vivent dans une racine React à part, hors des contextes de la page). */
const navigationFacet = Facet.define<NavigationProjet | null, NavigationProjet | null>({
  combine: (v) => v[0] ?? null,
});

const majCibles = StateEffect.define<Map<string, CibleMention>>();
const champCibles = StateField.define<Map<string, CibleMention>>({
  create: () => new Map(),
  update: (v, tr) => {
    for (const e of tr.effects) if (e.is(majCibles)) return e.value;
    return v;
  },
});

/** Une racine React montée dans un widget, démontée quand CodeMirror le jette. */
function monter(dom: HTMLElement, nav: NavigationProjet | null, contenu: React.ReactNode): Root {
  const racine = createRoot(dom);
  racine.render(<ContexteNavigation.Provider value={nav}>{contenu}</ContexteNavigation.Provider>);
  return racine;
}

class WidgetBloc extends WidgetType {
  private racine: Root | null = null;
  constructor(
    readonly texte: string,
    readonly type: string,
  ) {
    super();
  }
  eq(autre: WidgetBloc) {
    return autre.texte === this.texte;
  }
  toDOM(view: EditorView) {
    const dom = document.createElement("div");
    dom.className = "cm-bloc-solo";
    const code = codeDuBloc(this.texte);
    dom.title = `Bloc ${this.type}${code ? ` « ${code} »` : ""} — cliquer pour éditer le texte`;
    // Au clic, pas à l'appui : une sélection qui commence ou passe sur le
    // composant, un clic droit, un défilement au doigt ne le rouvrent pas.
    dom.addEventListener("click", (e) => {
      // Un lien ou un bouton du composant garde son clic.
      if (e.button !== 0 || (e.target as HTMLElement).closest("a, button")) return;
      if (!(window.getSelection()?.isCollapsed ?? true)) return;
      e.preventDefault();
      const pos = view.posAtDOM(dom);
      const ligne = view.state.doc.lineAt(pos);
      view.dispatch({ selection: { anchor: Math.min(ligne.to + 1, view.state.doc.length) } });
      view.focus();
    });
    this.racine = monter(dom, view.state.facet(navigationFacet), <ApercuBloc texte={this.texte} type={this.type} />);
    // L'identifiant, à lire pour le dicter : « rangée a, b dans stx1 ».
    if (code) {
      const etiquette = document.createElement("span");
      etiquette.className = "cm-bloc-code";
      etiquette.textContent = code;
      dom.appendChild(etiquette);
    }
    return dom;
  }
  destroy() {
    // Démonter pendant le rendu de React le fâcherait : on laisse finir.
    const r = this.racine;
    this.racine = null;
    if (r) window.setTimeout(() => r.unmount(), 0);
  }
  ignoreEvent() {
    return true;
  }
}

class WidgetMention extends WidgetType {
  private racine: Root | null = null;
  constructor(
    readonly code: string,
    readonly libelle: string | undefined,
    readonly connu: boolean,
  ) {
    super();
  }
  eq(autre: WidgetMention) {
    return autre.code === this.code && autre.libelle === this.libelle && autre.connu === this.connu;
  }
  toDOM(view: EditorView) {
    const dom = document.createElement("span");
    dom.className = "cm-mention-solo";
    this.racine = monter(dom, view.state.facet(navigationFacet), <Mention code={this.code}>{this.libelle}</Mention>);
    return dom;
  }
  destroy() {
    const r = this.racine;
    this.racine = null;
    if (r) window.setTimeout(() => r.unmount(), 0);
  }
  ignoreEvent() {
    return false;
  }
}

function touche(state: EditorState, de: number, a: number): boolean {
  return state.selection.ranges.some((r) => r.from <= a && r.to >= de);
}

function decorations(state: EditorState): DecorationSet {
  const texte = state.doc.toString();
  const cibles = state.field(champCibles);
  const deco: Range<Decoration>[] = [];
  const blocs = trouverBlocs(texte);
  const caches: [number, number][] = [];
  for (const b of blocs) {
    if (touche(state, b.de, b.a)) {
      deco.push(Decoration.mark({ class: "cm-bloc-brut" }).range(b.de, b.a));
      continue;
    }
    deco.push(Decoration.replace({ widget: new WidgetBloc(b.texte, b.type), block: true }).range(b.de, b.a));
    caches.push([b.de, b.a]);
  }
  for (const m of texte.matchAll(MOTIF_MENTION)) {
    const de = m.index ?? 0;
    const a = de + m[0].length;
    if (caches.some(([d, f]) => de >= d && a <= f)) continue;
    if (touche(state, de, a)) {
      deco.push(Decoration.mark({ class: "cm-mention-brut" }).range(de, a));
    } else {
      const code = m[1].trim();
      deco.push(
        Decoration.replace({ widget: new WidgetMention(code, m[2]?.trim(), cibles.has(code)) }).range(de, a),
      );
    }
  }
  return Decoration.set(deco, true);
}

const champApercu = StateField.define<DecorationSet>({
  create: decorations,
  update: (v, tr) => (tr.docChanged || tr.selection || tr.effects.some((e) => e.is(majCibles)) ? decorations(tr.state) : v),
  provide: (f) => EditorView.decorations.from(f),
});

/** `[[` propose les éléments du projet ; `:::` en début de ligne, les composants. */
function completer(ctx: CompletionContext): CompletionResult | null {
  const mention = ctx.matchBefore(/\[\[[^\]\n]*/);
  if (mention) {
    const cibles = [...ctx.state.field(champCibles).values()];
    const ferme = ctx.state.sliceDoc(ctx.pos, ctx.pos + 2) === "]]";
    return {
      from: mention.from + 2,
      options: cibles.map((c) => ({
        label: c.code,
        detail: c.titre ?? undefined,
        info: c.genre === "ideation" ? "idéation" : c.genre === "note" ? "note" : c.type_code,
        apply: ferme ? c.code : `${c.code}]]`,
      })),
      validFor: /^[^\]\n]*$/,
    };
  }
  const bloc = ctx.matchBefore(/^:::\s*[a-z-]*/);
  if (bloc) {
    return {
      from: bloc.from,
      options: COMPOSANTS.map((c) => ({
        label: `::: ${c.type}`,
        detail: c.libelle,
        apply: avecCode(c.gabarit, prochainCode(c.type, ctx.state.doc.toString())),
      })),
    };
  }
  return null;
}

const style = HighlightStyle.define([
  { tag: tags.heading1, fontSize: "1.5em", fontWeight: "700" },
  { tag: tags.heading2, fontSize: "1.25em", fontWeight: "700" },
  { tag: tags.heading3, fontSize: "1.1em", fontWeight: "600" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "#6366f1" },
  { tag: tags.monospace, fontFamily: "ui-monospace, monospace", fontSize: "0.9em" },
  { tag: tags.quote, fontStyle: "italic", opacity: "0.8" },
  { tag: [tags.processingInstruction, tags.meta], opacity: "0.45" },
]);

const theme = EditorView.theme({
  "&": { backgroundColor: "transparent", color: "var(--c-fg, inherit)", height: "100%" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "inherit", lineHeight: "1.65", overflow: "auto" },
  ".cm-content": { padding: "12px 4px 40vh", caretColor: "currentColor" },
  ".cm-line": { padding: "0 2px" },
  ".cm-placeholder": { opacity: "0.5" },
  ".cm-bloc-solo": {
    position: "relative",
    margin: "6px 0",
    padding: "8px",
    border: "1px solid var(--c-bord, #ddd)",
    borderRadius: "8px",
    cursor: "text",
  },
  ".cm-bloc-solo:hover": { borderColor: "#818cf8" },
  ".cm-bloc-code": {
    position: "absolute",
    top: "-9px",
    right: "8px",
    padding: "0 6px",
    borderRadius: "999px",
    border: "1px solid var(--c-bord, #ddd)",
    backgroundColor: "var(--c-surface, #fff)",
    fontFamily: "ui-monospace, monospace",
    fontSize: "10px",
    lineHeight: "16px",
    opacity: "0.8",
  },
  ".cm-bloc-brut": { fontFamily: "ui-monospace, monospace", fontSize: "0.88em", backgroundColor: "rgba(99,102,241,0.06)" },
  ".cm-mention-brut": { color: "#6366f1", fontFamily: "ui-monospace, monospace", fontSize: "0.9em" },
  ".cm-tooltip-autocomplete": { borderRadius: "6px" },
});

export interface PropsEditeur {
  valeur: string;
  onChange: (valeur: string) => void;
  onSauver: () => void;
  cibles: Map<string, CibleMention> | undefined;
  navigation: NavigationProjet | null;
  /** Donne la vue au parent : la barre d'outils y insère des composants. */
  onPret?: (vue: EditorView) => void;
  /** Mode dictée : les mots-clés prononcés deviennent une mise en forme. */
  dictee?: boolean;
}

/** Quand appliquer la dictée. Sur Android, CodeMirror reçoit le clavier par
 *  l'API EditContext : la fin de composition n'y est **pas** un événement DOM,
 *  et le texte dicté arrive pendant la composition — la dictée ne partait donc
 *  jamais pour ce qui se termine par « fin de … ». On attend que le texte se
 *  pose : plus rien n'a bougé depuis un instant et la composition est finie,
 *  ou, si le clavier la garde ouverte (Gboard laisse le dernier mot souligné),
 *  après un délai plus long — CodeMirror recale la composition en cours. */
function planificateurDictee(): (vue: EditorView) => void {
  let minuterie = 0;
  return (vue) => {
    window.clearTimeout(minuterie);
    const depuis = Date.now();
    const appliquer = () => appliquerDictee(vue, resolveurMentions(vue.state.field(champCibles).values()));
    const essayer = () => {
      if (!vue.composing) return appliquer();
      if (Date.now() - depuis < 1500) {
        minuterie = window.setTimeout(essayer, 250);
        return;
      }
      // Le clavier garde le dernier mot ouvert (« sdx1 » souligné) : changer la
      // ligne sous lui, il le réécrirait à sa frappe suivante. On lui fait
      // valider le mot — quitter le champ et y revenir clôt la composition —
      // puis on applique.
      vue.contentDOM.blur();
      vue.focus();
      minuterie = window.setTimeout(appliquer, 80);
    };
    minuterie = window.setTimeout(essayer, 300);
  };
}

export default function EditeurMarkdown({
  valeur,
  onChange,
  onSauver,
  cibles,
  navigation,
  onPret,
  dictee = false,
}: PropsEditeur) {
  const hote = useRef<HTMLDivElement>(null);
  const vue = useRef<EditorView | null>(null);
  // Les rappels changent à chaque rendu du parent ; l'éditeur, lui, n'est créé
  // qu'une fois — il lit toujours les derniers.
  const rappels = useRef({ onChange, onSauver, dictee });
  rappels.current = { onChange, onSauver, dictee };
  const dernierPointeur = useRef("");
  const planifier = useRef(planificateurDictee()).current;

  useEffect(() => {
    if (!hote.current) return;
    const extensions: Extension[] = [
      history(),
      closeBrackets(),
      markdown(),
      syntaxHighlighting(style),
      EditorView.lineWrapping,
      placeholderCm("Écris ici. « [[ » cite un élément du projet, « ::: » insère un composant de Solo."),
      autocompletion({ override: [completer] }),
      keymap.of([
        { key: "Mod-s", preventDefault: true, run: () => (rappels.current.onSauver(), true) },
        { key: "Mod-b", run: (v) => envelopper(v, "gras") },
        { key: "Mod-i", run: (v) => envelopper(v, "italique") },
        { key: "Mod-k", run: lien },
        { key: "Mod-Shift-8", run: (v) => prefixer(v, "puce") },
        { key: "Mod-Shift-7", run: (v) => prefixer(v, "numero") },
        { key: "Mod-Shift-9", run: (v) => prefixer(v, "tache") },
        indentWithTab,
        ...defaultKeymap,
        ...historyKeymap,
      ]),
      champCibles,
      navigationFacet.of(navigation),
      champApercu,
      theme,
      EditorView.updateListener.of((u) => {
        if (!u.docChanged) return;
        rappels.current.onChange(u.state.doc.toString());
        const tape = u.transactions.some((t) => t.isUserEvent("input.type") || t.isUserEvent("input.complete"));
        // Hors de la mise à jour en cours : CodeMirror refuse qu'on en lance une
        // pendant qu'il en applique une.
        if (rappels.current.dictee && tape) planifier(u.view);
      }),
      EditorView.domEventHandlers({
        compositionend: (_e, v) => {
          if (rappels.current.dictee) planifier(v);
        },
        pointerdown: (e) => {
          dernierPointeur.current = e.pointerType;
          return false;
        },
        // Le clic droit ne réveille ni le menu de la vue web (Recharger,
        // Inspecter…) ni ceux de l'application autour : la barre de mise en
        // forme et les raccourcis font ce travail. L'appui long au doigt garde
        // le menu natif, seul moyen de coller dans une page servie en http.
        contextmenu: (e) => {
          e.stopPropagation();
          if (dernierPointeur.current === "mouse") e.preventDefault();
          return true;
        },
      }),
    ];
    const v = new EditorView({ state: EditorState.create({ doc: valeur, extensions }), parent: hote.current });
    vue.current = v;
    onPret?.(v);
    return () => {
      v.destroy();
      vue.current = null;
    };
    // L'éditeur est recréé par la clé du parent (une autre note), pas par la valeur.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (vue.current && cibles) vue.current.dispatch({ effects: majCibles.of(cibles) });
  }, [cibles]);

  return <div ref={hote} className="h-full min-h-[50vh] text-[15px]" />;
}

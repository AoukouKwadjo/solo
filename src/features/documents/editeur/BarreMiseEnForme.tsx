import { redo, undo } from "@codemirror/commands";
import type { EditorView } from "@codemirror/view";
import {
  AtSign,
  Bold,
  Code,
  Heading1,
  Heading2,
  Heading3,
  Italic,
  Link2,
  List,
  ListChecks,
  ListOrdered,
  Mic,
  Plus,
  Quote,
  Redo2,
  Strikethrough,
  Undo2,
  type LucideIcon,
} from "lucide-react";

import { Popover, PopoverContent, PopoverTrigger } from "../../../components/ui";
import { avecCode, COMPOSANTS, composantDepuis, prochainCode } from "./blocs";
import { AIDE_DICTEE } from "./dictee";
import { AIDE_VOIX } from "./voix";
import { envelopper, lien, prefixer, type Enveloppe, type Prefixe } from "./mise-en-forme";

interface Props {
  vue: () => EditorView | null;
  dictee: boolean;
  onDictee: (actif: boolean) => void;
  onInserer: (texte: string, completion?: boolean) => void;
  /** La reconnaissance d'Android, quand l'app en a une. */
  voix?: { disponible: boolean; actif: boolean; basculer: () => void };
}

type Geste = { icone: LucideIcon; titre: string; faire: (v: EditorView) => boolean };

const env = (q: Enveloppe) => (v: EditorView) => envelopper(v, q);
const pre = (q: Prefixe) => (v: EditorView) => prefixer(v, q);

/** Annuler / rétablir : l'historique de l'éditeur, gestes de la barre et de la
 *  dictée compris. */
const historique = (faire: (v: EditorView) => boolean) => (v: EditorView) => {
  faire(v);
  v.focus();
  return true;
};

const GESTES: Geste[][] = [
  [
    { icone: Undo2, titre: "Annuler (Ctrl+Z)", faire: historique(undo) },
    { icone: Redo2, titre: "Rétablir (Ctrl+Y)", faire: historique(redo) },
  ],
  [
    { icone: Bold, titre: "Gras (Ctrl+B)", faire: env("gras") },
    { icone: Italic, titre: "Italique (Ctrl+I)", faire: env("italique") },
    { icone: Strikethrough, titre: "Barré", faire: env("barre") },
    { icone: Code, titre: "Code", faire: env("code") },
    { icone: Link2, titre: "Lien (Ctrl+K)", faire: lien },
  ],
  [
    { icone: Heading1, titre: "Titre 1", faire: pre("titre1") },
    { icone: Heading2, titre: "Titre 2", faire: pre("titre2") },
    { icone: Heading3, titre: "Titre 3", faire: pre("titre3") },
  ],
  [
    { icone: List, titre: "Liste à puces", faire: pre("puce") },
    { icone: ListOrdered, titre: "Liste numérotée", faire: pre("numero") },
    { icone: ListChecks, titre: "Case à cocher", faire: pre("tache") },
    { icone: Quote, titre: "Citation", faire: pre("citation") },
  ],
];

const bouton =
  "flex h-9 w-9 shrink-0 items-center justify-center rounded-md text-muted transition hover:bg-fg/10 hover:text-fg active:bg-fg/15";

/** La barre de mise en forme : elle agit sur la sélection, ou sur la ligne du
 *  curseur. En haut de la page (au téléphone, le clavier cache le bas), elle défile de côté ;
 *  ses boutons font la taille d'un doigt. `onMouseDown` retient le focus : sans
 *  lui, toucher un bouton fermerait le clavier et perdrait la sélection. */
export function BarreMiseEnForme({ vue, dictee, onDictee, onInserer, voix }: Props) {
  return (
    <div className="flex items-center gap-0.5 overflow-x-auto overscroll-x-contain px-1 py-1 [scrollbar-width:none]">
      {GESTES.map((groupe, i) => (
        <div key={i} className="flex items-center gap-0.5 border-r border-bord pr-0.5 last:border-r-0">
          {groupe.map((g) => (
            <button
              key={g.titre}
              type="button"
              title={g.titre}
              aria-label={g.titre}
              className={bouton}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                const v = vue();
                if (v) g.faire(v);
              }}
            >
              <g.icone className="h-4 w-4" />
            </button>
          ))}
        </div>
      ))}
      <button
        type="button"
        title="Citer un élément du projet"
        aria-label="Citer un élément du projet"
        className={bouton}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => onInserer("[[", true)}
      >
        <AtSign className="h-4 w-4" />
      </button>
      <Popover>
        <PopoverTrigger asChild>
          <button type="button" title="Insérer un composant de Solo" aria-label="Insérer un composant" className={bouton}>
            <Plus className="h-4 w-4" />
          </button>
        </PopoverTrigger>
        <PopoverContent align="end" className="w-48 p-1">
          {COMPOSANTS.map((c) => (
            <button
              key={c.type}
              type="button"
              className="block w-full rounded px-2 py-1.5 text-left text-sm text-fg hover:bg-fg/10"
              // Une sélection devient le contenu du composant, au lieu d'être
              // remplacée par son gabarit.
              onClick={() => {
                const v = vue();
                const r = v?.state.selection.main;
                const choisi = v && r ? v.state.sliceDoc(r.from, r.to) : "";
                const bloc = composantDepuis(c.type, choisi) ?? c.gabarit;
                // Un identifiant proposé (le premier libre), modifiable comme
                // toute propriété : il sert à viser le bloc à la voix.
                onInserer(v ? avecCode(bloc, prochainCode(c.type, v.state.doc.toString())) : bloc);
              }}
            >
              {c.libelle}
            </button>
          ))}
        </PopoverContent>
      </Popover>
      {voix?.disponible ? (
        // Dans l'app : le micro lance la reconnaissance d'Android ; l'aide
        // vit dans la bande d'écoute (`BarreVoix`).
        <button
          type="button"
          title={voix.actif ? "Arrêter l'écoute" : "Dicter (reconnaissance vocale d'Android)"}
          aria-pressed={voix.actif}
          onClick={voix.basculer}
          className={`${bouton} ${voix.actif ? "bg-rose-500/15 text-rose-600" : ""}`}
        >
          <Mic className="h-4 w-4" />
        </button>
      ) : (
        <Popover>
          <PopoverTrigger asChild>
            <button
              type="button"
              title="Dictée : les mots-clés prononcés mettent en forme"
              aria-pressed={dictee}
              className={`${bouton} ${dictee ? "bg-rose-500/15 text-rose-600" : ""}`}
            >
              <Mic className="h-4 w-4" />
            </button>
          </PopoverTrigger>
          <ContenuAide dictee={dictee} onDictee={onDictee} />
        </Popover>
      )}
    </div>
  );
}

/** L'aide de la voix, dans une bulle bornée à la place disponible et
 *  défilante : sous le clavier du téléphone, elle dépassait de l'écran sans
 *  qu'on puisse la lire. `voix` ajoute ce qui est propre à la reconnaissance
 *  d'Android. */
export function ContenuAide({
  dictee,
  onDictee,
  voix = false,
}: {
  dictee: boolean;
  onDictee: (actif: boolean) => void;
  voix?: boolean;
}) {
  const ligne = (r: { dire: string; fait: string }) => (
    <tr key={r.dire} className="border-t border-bord">
      <td className="py-1 pr-2 font-medium text-fg">« {r.dire} »</td>
      <td className="py-1 text-muted">{r.fait}</td>
    </tr>
  );
  return (
    <PopoverContent
      align="end"
      collisionPadding={8}
      className="max-h-[var(--radix-popover-content-available-height)] w-[min(20rem,calc(100vw-1rem))] touch-pan-y overflow-y-auto overscroll-contain p-3 text-xs"
    >
      {voix && (
        <>
          <p className="mb-1 text-sm font-semibold text-fg">Reconnaissance d'Android</p>
          <p className="mb-2 text-muted">
            <b>Écriture</b> : tu dictes, les mots-clés mettent en forme ; une commande sur un bloc demande « Solo »
            devant. <b>Commande</b> : chaque phrase est une commande, rien n'est écrit. Parmi ce qu'Android a cru
            entendre, Solo garde ce qui a un sens dans la note.
          </p>
          <table className="mb-3 w-full">
            <tbody>{AIDE_VOIX.map(ligne)}</tbody>
          </table>
        </>
      )}
      <label className="mb-2 flex items-center gap-2 text-sm font-semibold text-fg">
        <input type="checkbox" checked={dictee} onChange={(e) => onDictee(e.target.checked)} />
        {voix ? "Aussi avec le micro du clavier" : "Mise en forme par la voix"}
      </label>
      <p className="mb-2 text-muted">
        Dicte avec le micro de ton clavier ; ces mots-clés deviennent une mise en forme. Hors dictée, laisse-la
        éteinte : « titre » tapé au clavier deviendrait un titre.
      </p>
      <table className="w-full">
        <tbody>{AIDE_DICTEE.map(ligne)}</tbody>
      </table>
    </PopoverContent>
  );
}

import { useCallback, useEffect, useRef, useState } from "react";
import { redo, undo } from "@codemirror/commands";
import type { EditorView } from "@codemirror/view";

import { voixApi, type EvenementVoix } from "../../../lib/bridge-api";
import type { CibleMention } from "../../../types";
import { prochainCode } from "./blocs";
import { dicterLignes, resolveurMentions } from "./dictee";
import { commandeDeLigne, planifier, vocabulaire, type ModeVoix, type Plan } from "./voix";

const CLE_MODE = "solo-voix-mode";

export type Retour = { texte: string; genre: "ok" | "incompris" | "info" | "erreur" };
type Attente = Extract<Plan, { genre: "commande" }> & { doc: string };

export interface EcouteVoix {
  disponible: boolean;
  actif: boolean;
  /** Android écoute (entre deux silences, il repart tout seul). */
  pret: boolean;
  mode: ModeVoix;
  partiel: string;
  retour: Retour | null;
  attente: Attente | null;
  basculer: () => void;
  arreter: () => void;
  choisirMode: (m: ModeVoix) => void;
  confirmer: () => void;
  refuser: () => void;
}

const ERREURS: Record<string, string> = {
  "micro-refuse": "Micro refusé : autorise-le à Solo dans les réglages d'Android.",
  reseau: "Pas de réseau, et le français n'est pas installé pour la reconnaissance sur l'appareil.",
  langue: "Le français n'est pas disponible pour la reconnaissance de cet appareil.",
  bloquee: "La reconnaissance ne répond plus : relance-la.",
};

/** Efface les `nombre` mots avant le curseur (et l'espace qui les suivait). */
function effacerMots(v: EditorView, nombre: number) {
  const fin = v.state.selection.main.head;
  const avant = v.state.sliceDoc(0, fin);
  const m = new RegExp(`(?:\\S+\\s*){1,${nombre}}$`).exec(avant);
  if (!m || m[0] === "") return;
  v.dispatch({ changes: { from: fin - m[0].length, to: fin }, userEvent: "delete.dictee" });
}

/** Efface la ligne du curseur ; vide, celle d'avant (on vient de dire « à la
 *  ligne », c'est la ligne dictée qu'on veut retirer). */
function effacerLigne(v: EditorView) {
  const { doc } = v.state;
  let ligne = doc.lineAt(v.state.selection.main.head);
  if (ligne.text.trim() === "" && ligne.number > 1) ligne = doc.line(ligne.number - 1);
  const de = ligne.number < doc.lines ? ligne.from : Math.max(0, ligne.from - 1);
  const a = ligne.number < doc.lines ? ligne.to + 1 : ligne.to;
  v.dispatch({ changes: { from: de, to: a }, selection: { anchor: de }, userEvent: "delete.dictee" });
}

/** La dictée par la reconnaissance d'Android, dans l'éditeur d'une note :
 *  chaque phrase entendue devient un plan (`voix.ts`), appliqué au document —
 *  sauf une suppression ou un remplacement, qui attend « oui ». */
export function useEcouteVoix(
  vue: () => EditorView | null,
  cibles: Map<string, CibleMention> | undefined,
): EcouteVoix {
  const [disponible] = useState(() => voixApi.disponible());
  const [actif, setActif] = useState(false);
  const [pret, setPret] = useState(false);
  const [mode, setMode] = useState<ModeVoix>(() =>
    localStorage.getItem(CLE_MODE) === "commande" ? "commande" : "ecriture",
  );
  const [partiel, setPartiel] = useState("");
  const [retour, setRetour] = useState<Retour | null>(null);
  const [attente, setAttente] = useState<Attente | null>(null);
  const etat = useRef({ mode, attente, cibles });
  etat.current = { mode, attente, cibles };

  const appliquer = useCallback(
    (a: Attente) => {
      const v = vue();
      if (!v) return;
      // Le document a bougé depuis la phrase : les positions ne valent plus.
      if (v.state.doc.toString() !== a.doc) {
        setRetour({ texte: "Le document a changé depuis : redis la commande.", genre: "info" });
        return;
      }
      v.dispatch({ changes: a.modifs, userEvent: "input.dictee" });
      setRetour({ texte: `${a.resume} — « annule » pour revenir.`, genre: "ok" });
    },
    [vue],
  );

  const traiter = useCallback(
    (e: EvenementVoix) => {
      if (e.type === "pret") return setPret(true);
      if (e.type === "partiel") return setPartiel(e.texte);
      if (e.type === "arret") {
        setActif(false);
        setPret(false);
        setPartiel("");
        return;
      }
      if (e.type === "erreur") {
        setActif(false);
        setPret(false);
        setPartiel("");
        setRetour({ texte: ERREURS[e.raison] ?? `Reconnaissance interrompue (${e.raison}).`, genre: "erreur" });
        return;
      }

      setPartiel("");
      const v = vue();
      if (!v) return;
      const { mode, attente, cibles } = etat.current;
      const resoudre = resolveurMentions(cibles?.values() ?? []);
      const doc = v.state.doc.toString();
      const plan = planifier(e.hypotheses, doc, v.state.selection.main.head, mode, resoudre, attente !== null);
      if (!plan) return;

      switch (plan.genre) {
        case "controle":
          if (plan.action === "annuler") {
            undo(v);
            setRetour({ texte: "Annulé.", genre: "ok" });
          } else if (plan.action === "retablir") {
            redo(v);
            setRetour({ texte: "Rétabli.", genre: "ok" });
          } else if (plan.action === "arreter") {
            voixApi.arreter();
          } else if (plan.action === "effacerMot") {
            effacerMots(v, plan.nombre ?? 1);
            setRetour({ texte: "Mot effacé — « annule » pour revenir.", genre: "ok" });
          } else if (plan.action === "effacerLigne") {
            effacerLigne(v);
            setRetour({ texte: "Ligne effacée — « annule » pour revenir.", genre: "ok" });
          } else if (attente) {
            setAttente(null);
            if (plan.action === "confirmer") appliquer(attente);
            else setRetour({ texte: "Abandonné.", genre: "info" });
          }
          return;
        case "commande":
          if (plan.destructif) {
            setAttente({ ...plan, doc });
            setRetour(null);
          } else {
            appliquer({ ...plan, doc });
          }
          return;
        case "incompris":
          setRetour({ texte: `Pas compris : « ${plan.entendu} »`, genre: "incompris" });
          return;
        case "texte": {
          // La phrase rejoint ce qui est déjà sur la ligne, et le tout reçoit
          // ses mots-clés ligne par ligne (« puce … à la ligne puce … »).
          const r = v.state.selection.main;
          const ligne = v.state.doc.lineAt(r.from);
          const debut = v.state.sliceDoc(ligne.from, r.from);
          const colle = debut === "" || /\s$/.test(debut) || plan.texte.startsWith("\n");
          const precedente = ligne.number > 1 ? v.state.doc.line(ligne.number - 1).text : "";
          const nouveau = dicterLignes(debut + (colle ? "" : " ") + plan.texte, precedente, resoudre, (type, enCours) =>
            prochainCode(type, doc, enCours),
          );
          v.dispatch({
            changes: { from: ligne.from, to: r.to, insert: nouveau },
            selection: { anchor: ligne.from + nouveau.length },
            userEvent: "input.dictee",
          });
          // La ligne reconstituée est peut-être une commande dite en plusieurs
          // fois : elle s'applique alors (après confirmation si elle détruit).
          const apres = v.state.doc.lineAt(v.state.selection.main.head);
          const commande = /\n/.test(nouveau) ? null : commandeDeLigne(v.state.doc.toString(), apres.from, apres.to);
          if (commande) {
            const docLigne = v.state.doc.toString();
            if (commande.destructif) setAttente({ ...commande, doc: docLigne });
            else appliquer({ ...commande, doc: docLigne });
            return;
          }
          setRetour(null);
          return;
        }
      }
    },
    [vue, appliquer],
  );

  useEffect(() => (disponible ? voixApi.ecouter(traiter) : undefined), [disponible, traiter]);
  // Quitter la note coupe le micro.
  useEffect(() => () => voixApi.arreter(), []);

  const demarrer = () => {
    const v = vue();
    const r = voixApi.demarrer(vocabulaire(v?.state.doc.toString() ?? "", etat.current.cibles?.values() ?? []));
    if (r === "indisponible") {
      setRetour({ texte: "Aucune reconnaissance vocale sur cet appareil.", genre: "erreur" });
      return;
    }
    setActif(true);
    setRetour(r === "autorisation" ? { texte: "Android demande l'accès au micro.", genre: "info" } : null);
  };

  const arreter = () => {
    voixApi.arreter();
    setActif(false);
    setPret(false);
    setPartiel("");
  };

  return {
    disponible,
    actif,
    pret,
    mode,
    partiel,
    retour,
    attente,
    basculer: () => (actif ? arreter() : demarrer()),
    arreter,
    choisirMode: (m) => {
      setMode(m);
      localStorage.setItem(CLE_MODE, m);
    },
    confirmer: () => {
      const a = etat.current.attente;
      setAttente(null);
      if (a) appliquer(a);
    },
    refuser: () => {
      setAttente(null);
      setRetour({ texte: "Abandonné.", genre: "info" });
    },
  };
}

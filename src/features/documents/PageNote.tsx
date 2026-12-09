import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import type { EditorView } from "@codemirror/view";
import { ChevronLeft, Eye, Save } from "lucide-react";

import { Badge, Button } from "../../components/ui";
import { notesApi } from "../../lib/bridge-api";
import { useCompact } from "../../lib/mode-client";
import { useNotificationsStore } from "../../stores/notifications";
import type { NoteProjet } from "../../types";
import { useCibles } from "../mentions/Mention";
import { useNavigationProjet } from "../mentions/navigation";
import { BarreMiseEnForme } from "./editeur/BarreMiseEnForme";
import { BarreVoix } from "./editeur/BarreVoix";
import { useEcouteVoix } from "./editeur/useEcouteVoix";
import { resolveurMentions } from "./editeur/dictee";
import { ETAT_NOTE } from "./etat";

// CodeMirror ne se charge qu'en écrivant une note : le reste de Solo n'a pas à
// le porter.
const EditeurMarkdown = lazy(() => import("./editeur/EditeurMarkdown"));

const CLE_DICTEE = "solo-dictee";

/** Documents › Notes › créer / modifier — une page de la ressource Notes.
 *
 *  ```
 *  ┌ ‹ Notes · [Titre de la note………]  à envoyer   [👁 Voir] [💾] ┐
 *  │ B I S ` 🔗 │ H1 H2 H3 │ • 1. ☐ ❝ │ @ + 🎤                    │ ← en haut partout : au
 *  │ ## Décisions                                                 │   téléphone, le clavier
 *  │                                                              │   cache le bas
 *  │ ┌ décision ────────────────┐  ← bloc rendu, un clic l'ouvre │
 *  └──────────────────────────────────────────────────────────────┘
 *  ```
 *
 *  Enregistré deux secondes après la dernière frappe (Ctrl+S tout de suite). */
export function PageNote({
  projetId,
  code,
  onRetour,
  onVoir,
  onCreee,
}: {
  projetId: number;
  /** `null` : une nouvelle note. */
  code: string | null;
  onRetour: () => void;
  onVoir: (code: string) => void;
  /** Une note neuve a reçu son code : la page devient « modifier ». */
  onCreee: (code: string) => void;
}) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const navigation = useNavigationProjet();
  const cibles = useCibles(projetId);
  const compact = useCompact();

  const [note, setNote] = useState<NoteProjet | null>(null);
  const [titre, setTitre] = useState("");
  const [corps, setCorps] = useState("");
  const [charge, setCharge] = useState(false);
  const [sale, setSale] = useState(false);
  const [enCours, setEnCours] = useState(false);
  // Hors connexion, l'enregistrement automatique s'arrête : chaque frappe
  // ajouterait un geste à la file de l'appareil.
  const [horsLigne, setHorsLigne] = useState(false);
  const [dictee, setDictee] = useState(
    () => localStorage.getItem(CLE_DICTEE) === "1",
  );
  const vue = useRef<EditorView | null>(null);
  const voix = useEcouteVoix(useCallback(() => vue.current, []), cibles);
  // Une note créée ici reçoit son code en cours de frappe : ce n'est pas une
  // autre note, l'éditeur ne doit ni se recharger ni se recréer.
  const creeeIci = useRef<string | null>(null);
  const [session, setSession] = useState(0);
  const etat = useRef({ titre, corps, sale, code: note?.code ?? code });
  etat.current = { titre, corps, sale, code: note?.code ?? code };

  useEffect(() => {
    if (code && code === creeeIci.current) {
      creeeIci.current = null;
      return;
    }
    let vivant = true;
    setSession((x) => x + 1);
    setCharge(false);
    setSale(false);
    if (code === null) {
      setNote(null);
      setTitre("");
      setCorps("");
      setCharge(true);
      return;
    }
    notesApi
      .obtenir(projetId, code)
      .then((n) => {
        if (!vivant) return;
        setNote(n);
        setTitre(n.titre);
        setCorps(n.corps);
        setCharge(true);
      })
      .catch((e) => {
        if (!vivant) return;
        notifier(String(e), "erreur");
        onRetour();
      });
    return () => {
      vivant = false;
    };
    // `onRetour` change à chaque rendu du parent ; seule la note compte.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [code, projetId, notifier]);

  const sauver = useCallback(async () => {
    const { titre: t, corps: c, code: actuel } = etat.current;
    if (!t.trim() && !c.trim()) return;
    setEnCours(true);
    try {
      const n = await notesApi.enregistrer(projetId, actuel, t, c);
      setHorsLigne(false);
      setSale(false);
      setNote(n);
      if (actuel === null) {
        creeeIci.current = n.code;
        onCreee(n.code);
      }
    } catch (e) {
      const m = String(e);
      if (m.startsWith("MiseEnFile") || m.startsWith("HorsConnexion")) {
        setHorsLigne(true);
        setSale(false);
        // Une note neuve gardée hors connexion sera créée à la reprise : la
        // rééditer ici en créerait une seconde.
        if (actuel === null) onRetour();
      }
      notifier(m, "erreur");
    } finally {
      setEnCours(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projetId, notifier]);

  useEffect(() => {
    if (!sale || horsLigne) return;
    const t = window.setTimeout(() => void sauver(), 2000);
    return () => window.clearTimeout(t);
  }, [titre, corps, sale, horsLigne, sauver]);

  // En quittant la page avec des changements, on les garde.
  useEffect(
    () => () => {
      if (etat.current.sale) void sauver();
    },
    [sauver],
  );

  const inserer = (texte: string, ouvrirCompletion = false) => {
    const v = vue.current;
    if (!v) return;
    const { from, to } = v.state.selection.main;
    // Citer avec une sélection : elle désigne l'élément (son titre ou son
    // code). Retrouvé, la mention est posée ; sinon la sélection devient ce
    // qu'on cherche dans la liste des éléments.
    if (texte === "[[" && from !== to) {
      const choisi = v.state.sliceDoc(from, to);
      const code = resolveurMentions(cibles ? cibles.values() : [])(choisi);
      const insert = code ? `[[${code}]]` : `[[${choisi.trim()}`;
      v.dispatch({
        changes: { from, to, insert },
        selection: { anchor: from + insert.length },
      });
      v.focus();
      if (!code)
        void import("@codemirror/autocomplete").then(({ startCompletion }) =>
          startCompletion(v),
        );
      return;
    }
    const ligne = v.state.doc.lineAt(from);
    const avant = ouvrirCompletion || from === ligne.from ? "" : "\n";
    const apres = ouvrirCompletion ? "" : "\n";
    v.dispatch({
      changes: { from, to, insert: avant + texte + apres },
      selection: { anchor: from + avant.length + texte.length + apres.length },
    });
    v.focus();
    if (ouvrirCompletion) {
      void import("@codemirror/autocomplete").then(({ startCompletion }) =>
        startCompletion(v),
      );
    }
  };

  const basculerDictee = (actif: boolean) => {
    setDictee(actif);
    localStorage.setItem(CLE_DICTEE, actif ? "1" : "0");
  };

  const e = note ? ETAT_NOTE[note.etat] : null;
  const barre = (
    <BarreMiseEnForme
      vue={() => vue.current}
      dictee={dictee}
      onDictee={basculerDictee}
      onInserer={inserer}
      voix={voix}
    />
  );

  return (
    <div className="flex h-full flex-col bg-surface">
      <header className="flex flex-wrap items-center gap-2 border-b border-bord px-3 py-2">
        <button
          type="button"
          onClick={onRetour}
          className="flex items-center gap-0.5 rounded px-1 py-1 text-sm text-muted hover:bg-fg/10 hover:text-fg"
        >
          <ChevronLeft className="h-4 w-4" />
          Notes
        </button>
        <input
          value={titre}
          onChange={(ev) => {
            setTitre(ev.target.value);
            setSale(true);
          }}
          placeholder={code === null ? "Nouvelle note" : "Titre de la note"}
          className="min-w-[8rem] flex-1 bg-transparent text-lg font-bold text-fg outline-none placeholder:text-muted/60"
        />
        {sale ? (
          <Badge color="gray" size="sm">
            {horsLigne ? "non enregistrée (hors connexion)" : "modifiée…"}
          </Badge>
        ) : (
          e && (
            <Badge color={e.couleur} size="sm" title={e.aide}>
              {e.libelle}
            </Badge>
          )
        )}
        {/* Au téléphone, les actions passent sous le titre au lieu de le serrer. */}
        <div className="ml-auto flex items-center gap-2 max-md:ml-0 max-md:basis-full">
          {note && (
            <Button
              color="light"
              size="xs"
              onClick={() => {
                if (etat.current.sale) void sauver();
                onVoir(note.code);
              }}
              title="Voir la note"
            >
              <Eye className="h-3.5 w-3.5" />
            </Button>
          )}
          <Button
            color="light"
            size="xs"
            disabled={enCours}
            onClick={() => void sauver()}
            title="Enregistrer (Ctrl+S)"
          >
            <Save className="h-3.5 w-3.5" />
          </Button>
        </div>
      </header>

      {/* En haut, sur tous les écrans : au téléphone, le clavier recouvre le bas
          de la page (la vue web ne rétrécit pas toujours). */}
      <div className={`border-b border-bord ${compact ? "bg-surface2" : ""}`}>
        {barre}
      </div>
      <BarreVoix voix={voix} dictee={dictee} onDictee={basculerDictee} />

      <div className="min-h-0 flex-1 px-4">
        {charge ? (
          <Suspense
            fallback={
              <p className="p-4 text-sm text-muted">Chargement de l'éditeur…</p>
            }
          >
            <EditeurMarkdown
              key={session}
              valeur={corps}
              onChange={(v) => {
                setCorps(v);
                setSale(true);
              }}
              onSauver={() => void sauver()}
              cibles={cibles}
              navigation={navigation}
              dictee={dictee}
              onPret={(v) => {
                vue.current = v;
              }}
            />
          </Suspense>
        ) : (
          <p className="p-4 text-sm text-muted">Chargement de la note…</p>
        )}
      </div>
    </div>
  );
}

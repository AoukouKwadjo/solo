import { useCallback, useEffect, useMemo, useState } from "react";
import { FolderSync, NotebookPen, Plus, Search } from "lucide-react";

import { Badge, Button, TextInput } from "../../components/ui";
import { notesApi } from "../../lib/bridge-api";
import { surMachine } from "../../lib/mode-client";
import { useRevision } from "../../stores/connaissance";
import { useNotificationsStore } from "../../stores/notifications";
import type { NoteProjet, RapportNotes } from "../../types";
import { ETAT_NOTE, depuis, extrait } from "./etat";

/** Le compte rendu d'une synchronisation, en une phrase. */
export function direRapport(r: RapportNotes): string {
  const morceaux = [
    r.envoyees.length > 0 && `${r.envoyees.length} envoyée${r.envoyees.length > 1 ? "s" : ""}`,
    r.recues.length > 0 && `${r.recues.length} reçue${r.recues.length > 1 ? "s" : ""}`,
    r.conflits.length > 0 && `${r.conflits.length} en conflit`,
  ].filter(Boolean);
  return morceaux.length === 0 ? "Notes déjà à jour avec le projet." : `Notes : ${morceaux.join(", ")}.`;
}

/** Documents › Notes — la liste.
 *
 *  ```
 *  ┌ Notes (4) ─────────── [🔍] [⟳ Synchroniser avec le projet] [+ Nouvelle] ┐
 *  │ .solo/notes/ — l'IA du projet les lit, même sans Solo                    │
 *  ├──────────────────────┬──────────────────────┬──────────────────────────┤
 *  │ Réunion client       │ Idées de nommage     │ Plan de reprise           │
 *  │ On garde SQLite…     │ …                    │ …                         │
 *  │ à jour · il y a 2 h  │ à envoyer · 5 min    │ conflit  [Solo] [Projet]  │
 *  └──────────────────────┴──────────────────────┴──────────────────────────┘
 *  ``` */
export function ListeNotes({
  projetId,
  onVoir,
  onCreer,
}: {
  projetId: number;
  onVoir: (code: string) => void;
  onCreer: () => void;
}) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [notes, setNotes] = useState<NoteProjet[] | null>(null);
  const [recherche, setRecherche] = useState("");
  const [sync, setSync] = useState(false);
  const revision = useRevision(projetId);

  const charger = useCallback(() => {
    notesApi
      .lister(projetId)
      .then(setNotes)
      .catch((e) => {
        setNotes((n) => n ?? []);
        notifier(String(e), "erreur");
      });
  }, [projetId, notifier]);
  useEffect(() => charger(), [charger, revision]);

  const visibles = useMemo(() => {
    const q = recherche.trim().toLowerCase();
    return (notes ?? []).filter(
      (n) => !q || n.titre.toLowerCase().includes(q) || n.corps.toLowerCase().includes(q) || n.code.includes(q),
    );
  }, [notes, recherche]);

  const synchroniser = async () => {
    setSync(true);
    try {
      notifier(direRapport(await notesApi.synchroniser(projetId)), "succes");
    } catch (e) {
      // Depuis un appareil : « proposé à la machine », message passager.
      notifier(String(e), "erreur");
    } finally {
      setSync(false);
      charger();
    }
  };

  const trancher = async (n: NoteProjet, garder: "solo" | "projet") => {
    try {
      await notesApi.trancher(projetId, n.code, garder);
      notifier(`« ${n.titre} » : version ${garder === "solo" ? "de Solo" : "du projet"} gardée.`, "succes");
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      charger();
    }
  };

  const enAttente = (notes ?? []).filter((n) => n.etat !== "a-jour" && n.etat !== "envoyee").length;

  return (
    <div className="h-full space-y-4 overflow-y-auto bg-surface p-6">
      <section className="border border-bord bg-surface2 p-4">
        <div className="flex flex-wrap items-center gap-3">
          <NotebookPen className="h-6 w-6 shrink-0 text-amber-700" />
          <div className="min-w-0 flex-1 max-md:min-w-[calc(100%-2.5rem)]">
            <h2 className="text-base font-bold text-fg">
              Notes{notes && notes.length > 0 ? ` (${notes.length})` : ""}
            </h2>
            <p className="text-xs text-muted">
              Rangées aussi dans <code>.solo/notes/</code> : l'IA du projet les lit et peut y répondre, même
              sans Solo ouvert.
            </p>
          </div>
          <label className="relative">
            <Search className="pointer-events-none absolute top-1/2 left-2 h-3.5 w-3.5 -translate-y-1/2 text-muted" />
            <TextInput
              value={recherche}
              onChange={(e) => setRecherche(e.target.value)}
              placeholder="Chercher"
              className="w-40 pl-7"
            />
          </label>
          <Button
            color="light"
            size="sm"
            disabled={sync}
            onClick={() => void synchroniser()}
            title={
              surMachine()
                ? "Écrit dans .solo/notes/ ce qui a changé dans Solo, relit ce que le projet a changé"
                : "Proposé à ta machine, qui le fera après confirmation"
            }
          >
            <FolderSync className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
            Synchroniser avec le projet
            {enAttente > 0 && (
              <Badge color="warning" size="sm" className="ml-1.5">
                {enAttente}
              </Badge>
            )}
          </Button>
          <Button color="indigo" size="sm" onClick={onCreer}>
            <Plus className="mr-1.5 h-4 w-4" />
            Nouvelle note
          </Button>
        </div>
      </section>

      {notes === null ? (
        <p className="text-sm text-muted">Chargement…</p>
      ) : visibles.length === 0 ? (
        <div className="border border-dashed border-bord p-6 text-center text-sm text-muted">
          {notes.length === 0 ? (
            <>
              Aucune note. Écris la première — elle partira dans <code>.solo/notes/</code> à la prochaine
              synchronisation.
            </>
          ) : (
            "Aucune note ne correspond."
          )}
        </div>
      ) : (
        <ul className="grid grid-cols-[repeat(auto-fill,minmax(16rem,1fr))] gap-3">
          {visibles.map((n) => {
            const e = ETAT_NOTE[n.etat];
            return (
              <li key={n.code}>
                <div
                  role="button"
                  tabIndex={0}
                  onClick={() => onVoir(n.code)}
                  onKeyDown={(ev) => {
                    if (ev.key === "Enter") onVoir(n.code);
                  }}
                  className="flex h-full cursor-pointer flex-col gap-2 border border-bord bg-surface p-3 text-left transition hover:border-indigo-400 hover:shadow-sm"
                >
                  <h3 className="truncate text-sm font-semibold text-fg">{n.titre}</h3>
                  <p className="line-clamp-3 flex-1 text-xs text-muted">{extrait(n.corps) || "—"}</p>
                  <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted">
                    <Badge color={e.couleur} size="sm" title={e.aide}>
                      {e.libelle}
                    </Badge>
                    <span>{depuis(n.maj_le)}</span>
                    <code className="ml-auto truncate">{n.code}.md</code>
                  </div>
                  {n.etat === "conflit" && (
                    <div className="flex gap-2" onClick={(ev) => ev.stopPropagation()}>
                      <Button color="light" size="xs" onClick={() => void trancher(n, "solo")}>
                        Garder Solo
                      </Button>
                      <Button color="light" size="xs" onClick={() => void trancher(n, "projet")}>
                        Garder le projet
                      </Button>
                    </div>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

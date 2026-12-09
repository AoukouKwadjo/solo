import { useEffect, useState } from "react";
import { ChevronLeft, FolderSync, Pencil, Trash2 } from "lucide-react";

import { Badge, Button } from "../../components/ui";
import { notesApi } from "../../lib/bridge-api";
import { useRevision } from "../../stores/connaissance";
import { useNotificationsStore } from "../../stores/notifications";
import type { NoteProjet } from "../../types";
import { ETAT_NOTE, depuis } from "./etat";
import { direRapport } from "./ListeNotes";
import { RenduNote } from "./RenduNote";

/** Documents › Notes › voir — la note rendue, comme une page de Solo. */
export function VoirNote({
  projetId,
  code,
  onRetour,
  onModifier,
}: {
  projetId: number;
  code: string;
  onRetour: () => void;
  onModifier: () => void;
}) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const revision = useRevision(projetId);
  const [note, setNote] = useState<NoteProjet | null>(null);

  useEffect(() => {
    let vivant = true;
    notesApi
      .obtenir(projetId, code)
      .then((n) => vivant && setNote(n))
      .catch((e) => {
        notifier(String(e), "erreur");
        onRetour();
      });
    return () => {
      vivant = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projetId, code, revision, notifier]);

  const trancher = (garder: "solo" | "projet") =>
    notesApi
      .trancher(projetId, code, garder)
      .then(setNote)
      .catch((e) => notifier(String(e), "erreur"));

  const synchroniser = async () => {
    try {
      notifier(direRapport(await notesApi.synchroniser(projetId)), "succes");
      setNote(await notesApi.obtenir(projetId, code));
    } catch (e) {
      notifier(String(e), "erreur");
    }
  };

  const supprimer = async () => {
    if (
      !note ||
      !window.confirm(
        `Supprimer « ${note.titre} » ? La note et .solo/notes/${note.code}.md sont retirés.`,
      )
    ) {
      return;
    }
    try {
      await notesApi.supprimer(projetId, code);
      notifier(`« ${note.titre} » supprimée.`, "succes");
      onRetour();
    } catch (e) {
      notifier(String(e), "erreur");
    }
  };

  const e = note ? ETAT_NOTE[note.etat] : null;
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
        <h2 className="min-w-0 flex-1 truncate text-lg font-bold text-fg">
          {note?.titre ?? "…"}
        </h2>
        {e && (
          <Badge color={e.couleur} size="sm" title={e.aide}>
            {e.libelle}
          </Badge>
        )}
        {/* Au téléphone, les actions passent sous le titre au lieu de le serrer. */}
        <div className="ml-auto flex items-center gap-2 max-md:ml-0 max-md:basis-full">
          <Button color="indigo" size="xs" onClick={onModifier}>
            <Pencil className="mr-1 h-3.5 w-3.5" />
            Modifier
          </Button>
          <Button
            color="light"
            size="xs"
            onClick={() => void synchroniser()}
            title="Synchroniser les notes avec .solo/notes/"
          >
            <FolderSync className="h-3.5 w-3.5" />
          </Button>
          <Button
            color="light"
            size="xs"
            onClick={() => void supprimer()}
            title="Supprimer la note"
          >
            <Trash2 className="h-3.5 w-3.5 text-rose-500" />
          </Button>
        </div>
      </header>
      {note?.etat === "conflit" && (
        <div className="flex flex-wrap items-center gap-2 border-b border-bord bg-rose-500/5 px-4 py-2 text-xs text-fg">
          {ETAT_NOTE.conflit.aide}
          <Button
            color="light"
            size="xs"
            className="ml-auto"
            onClick={() => void trancher("solo")}
          >
            Garder Solo
          </Button>
          <Button
            color="light"
            size="xs"
            onClick={() => void trancher("projet")}
          >
            Garder le projet
          </Button>
        </div>
      )}
      <article className="min-h-0 flex-1 overflow-y-auto px-5 py-4">
        {note ? (
          <>
            <p className="mb-3 text-[11px] text-muted">
              <code>.solo/notes/{note.code}.md</code> · modifiée{" "}
              {depuis(note.maj_le)}
            </p>
            <RenduNote corps={note.corps} />
          </>
        ) : (
          <p className="text-sm text-muted">Chargement…</p>
        )}
      </article>
    </div>
  );
}

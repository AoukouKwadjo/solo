import { useState } from "react";

import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import { useWindowsStore } from "../../stores/windows";
import { TuileErreur } from "../../components/TuileErreur";

interface Props {
  fenetreId: string;
  projetId: number;
}

const champClass =
  "w-full rounded-md border border-bord bg-surface2 px-3 py-2 text-sm text-fg placeholder:text-muted focus:border-indigo-400 focus:outline-none";

/** Clone un projet : nouveau projet pré-rempli depuis la source ; nom et chemin
 *  (données uniques) modifiables. Le clone physique des fichiers viendra avec le
 *  Command Runner. */
export function CloneProjectForm({ fenetreId, projetId }: Props) {
  const source = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  const creer = useProjetsStore((s) => s.creer);
  const fermer = useWindowsStore((s) => s.fermer);
  const notifier = useNotificationsStore((s) => s.notifier);

  const [nom, setNom] = useState(source ? `${source.nom} (copie)` : "");
  const [chemin, setChemin] = useState(source ? `${source.chemin}-copie` : "");
  const [enCours, setEnCours] = useState(false);
  const [erreur, setErreur] = useState<string | null>(null);

  if (!source) {
    return <p className="text-sm text-muted">Projet source introuvable.</p>;
  }

  const valide = nom.trim() !== "" && chemin.trim() !== "";

  const cloner = async () => {
    if (!valide) return;
    setEnCours(true);
    setErreur(null);
    try {
      await creer({
        nom: nom.trim(),
        chemin: chemin.trim(),
        type: source.type,
        description: source.description,
      });
      notifier(`Projet « ${nom.trim()} » cloné.`, "succes");
      fermer(fenetreId);
    } catch (e) {
      setErreur(String(e));
      setEnCours(false);
    }
  };

  return (
    <div className="flex flex-col gap-3">
      <p className="text-xs text-muted">
        Clone de <span className="text-fg">{source.nom}</span> — ajuste les
        données uniques.
      </p>

      <label className="text-xs text-muted">Nom</label>
      <input
        className={champClass}
        value={nom}
        autoFocus
        onChange={(e) => setNom(e.target.value)}
      />

      <label className="text-xs text-muted">Chemin</label>
      <input
        className={champClass}
        value={chemin}
        onChange={(e) => setChemin(e.target.value)}
      />

      {erreur && <TuileErreur erreur={erreur} titre="Clonage impossible" compacte />}

      <div className="mt-1 flex justify-end gap-2">
        <button
          type="button"
          onClick={() => fermer(fenetreId)}
          className="rounded-md px-3 py-2 text-sm text-muted hover:text-fg"
        >
          Annuler
        </button>
        <button
          type="button"
          disabled={!valide || enCours}
          onClick={() => void cloner()}
          className="rounded-md bg-indigo-500 px-4 py-2 text-sm font-medium text-white transition hover:bg-indigo-400 disabled:opacity-50"
        >
          {enCours ? "Clonage…" : "Cloner"}
        </button>
      </div>
    </div>
  );
}

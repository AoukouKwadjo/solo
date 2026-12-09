import { useEffect, useMemo, useState } from "react";

import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import type { ElementConnaissance, EtatSquelette } from "../../types";
import { construireArbre } from "./arbre";
import { RenduElement } from "./RenduElement";
import { useRevision } from "../../stores/connaissance";

/** Connaissance ingérée d'un projet (rendu par type). « Rafraîchir » ré-ingère
 *  depuis le dossier `.claude/solo` du projet (chemin déjà connu). */
export function ConnaissanceProjet({
  projetId,
  cwd,
}: {
  projetId: number;
  cwd?: string;
}) {
  const projet = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [etat, setEtat] = useState<EtatSquelette | null>(null);
  const [enCours, setEnCours] = useState(false);
  const notifier = useNotificationsStore((s) => s.notifier);

  const chemin = projet?.chemin ?? cwd;

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  useEffect(() => {
    if (!chemin) return;
    connaissanceApi
      .etatSquelette(chemin)
      .then(setEtat)
      .catch(() => setEtat(null));
  }, [chemin]);

  const arbre = useMemo(() => construireArbre(elements), [elements]);
  const squeletteIncomplet = etat != null && (!etat.solo || !etat.claude);

  const rafraichir = () => {
    setEnCours(true);
    connaissanceApi
      .ingererProjet(projetId)
      .then((n) => {
        notifier(`${n} fichier(s) de connaissance ingéré(s).`, "succes");
        return connaissanceApi.lister(projetId).then(setElements);
      })
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setEnCours(false));
  };

  // Crée `.solo/` + `.claude/` (surtout .claude) s'ils manquent, puis ingère.
  const initialiser = () => {
    if (!projet || !chemin) return;
    setEnCours(true);
    connaissanceApi
      .genererSquelette({
        nom: projet.nom,
        chemin,
        type: projet.type,
        description: projet.description,
        commandes: [],
      })
      .then(() => connaissanceApi.etatSquelette(chemin).then(setEtat))
      .then(() => connaissanceApi.ingererProjet(projetId))
      .then(() => connaissanceApi.lister(projetId).then(setElements))
      .then(() => notifier(".solo/ et .claude/ initialisés.", "succes"))
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setEnCours(false));
  };

  return (
    <section className="rounded-xl border border-bord bg-surface2 p-5">
      <div className="mb-3 flex items-center justify-between gap-2">
        <h3 className="text-sm font-semibold text-fg">Connaissance</h3>
        <div className="flex gap-2">
          {squeletteIncomplet && (
            <button
              type="button"
              onClick={initialiser}
              disabled={enCours}
              className="rounded-md bg-emerald-500 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-emerald-400 disabled:opacity-50"
            >
              Initialiser .solo / .claude
            </button>
          )}
          <button
            type="button"
            onClick={rafraichir}
            disabled={enCours}
            className="rounded-md border border-bord px-3 py-1.5 text-xs text-fg/90 transition hover:bg-fg/10 disabled:opacity-50"
          >
            {enCours ? "Lecture…" : "Rafraîchir"}
          </button>
        </div>
      </div>

      {arbre.length === 0 ? (
        <p className="text-sm text-muted">
          Aucune connaissance ingérée. « Rafraîchir » lit le dossier{" "}
          <code className="rounded bg-fg/10 px-1">.solo</code> du projet.
        </p>
      ) : (
        <div className="space-y-3">
          {arbre.map((n) => (
            <RenduElement key={n.id} noeud={n} cwd={cwd} />
          ))}
        </div>
      )}
    </section>
  );
}

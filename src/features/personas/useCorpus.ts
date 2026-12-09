import { useCallback, useEffect, useState } from "react";

import { connaissanceApi, personasApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import type { CorpusPersonas } from "../../types";
import { useRevision } from "../../stores/connaissance";

/** Corpus du projet + corpus choisi, partagés par les trois onglets. */
export function useCorpus(projetId: number) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [corpus, setCorpus] = useState<CorpusPersonas[] | null>(null);
  const [choix, setChoix] = useState("");
  const [sync, setSync] = useState(false);

  const revision = useRevision(projetId);
  const charger = useCallback(
    () =>
      personasApi
        .lister(projetId)
        .then(setCorpus)
        .catch((e) => {
          notifier(String(e), "erreur");
          setCorpus([]);
        }),
    [projetId, notifier, revision],
  );

  useEffect(() => {
    void charger();
  }, [charger]);

  const synchroniser = () => {
    setSync(true);
    connaissanceApi
      .ingererCategorie(projetId, "personas")
      .then((n) => notifier(`${n} corpus de personas synchronisé(s).`, "succes"))
      .then(charger)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setSync(false));
  };

  const courant = corpus?.find((c) => c.chemin === choix) ?? corpus?.[0] ?? null;
  return { corpus, courant, setChoix, sync, synchroniser };
}


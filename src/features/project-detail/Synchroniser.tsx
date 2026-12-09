import { useCallback, useState } from "react";
import { RefreshCw } from "lucide-react";

import { Button } from "../../components/ui";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";

/** Ce qu'un onglet relit : tout `.solo/`, ou seulement les catégories dont il
 *  dépend (comme le module Diagrammes). */
export type PorteeSynchro = "projet" | readonly string[];

/** Relit `.solo/` puis prévient. Toute ingestion incrémente la révision de la
 *  connaissance (`apresIngestion`), donc chaque onglet qui la suit recharge —
 *  celui-ci comme les autres pages restées montées. */
export function useSynchroniser(projetId: number, portee: PorteeSynchro) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [sync, setSync] = useState(false);
  const cle = portee === "projet" ? "projet" : portee.join(",");

  const synchroniser = useCallback(async () => {
    setSync(true);
    try {
      let n = 0;
      if (portee === "projet") {
        n = await connaissanceApi.ingererProjet(projetId);
      } else {
        // Une à une : chaque catégorie purge puis relit la sienne, et l'agent
        // n'a pas à arbitrer deux miroirs du même dossier en même temps.
        for (const c of portee) n += await connaissanceApi.ingererCategorie(projetId, c);
      }
      notifier(
        n === 0
          ? "Synchronisé : aucun fichier .solo/ à relire."
          : `Synchronisé : ${n} fichier${n > 1 ? "s" : ""} .solo/ relu${n > 1 ? "s" : ""}.`,
        "succes",
      );
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setSync(false);
    }
    // `cle` résume `portee` : un tableau littéral changerait à chaque rendu.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projetId, cle, notifier]);

  return { sync, synchroniser };
}

/** Le bouton « Synchroniser » des onglets du module Projet. */
export function BoutonSynchroniser({
  projetId,
  portee,
  titre,
}: {
  projetId: number;
  portee: PorteeSynchro;
  /** L'infobulle : ce que ce bouton relit, dit à l'utilisateur. */
  titre?: string;
}) {
  const { sync, synchroniser } = useSynchroniser(projetId, portee);
  // Aussi depuis le téléphone : c'est l'agent qui relit `.solo/` sur la
  // machine. Hors connexion, un message passager le dit (`HorsConnexion`).
  return (
    <Button
      color="light"
      size="sm"
      onClick={() => void synchroniser()}
      disabled={sync}
      title={titre}
    >
      <RefreshCw className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
      {sync ? "Synchronisation…" : "Synchroniser"}
    </Button>
  );
}

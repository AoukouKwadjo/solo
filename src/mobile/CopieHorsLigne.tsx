import { useEffect } from "react";
import { CloudOff, RefreshCw } from "lucide-react";

import { copieApi, dansLAppMobile } from "../lib/bridge-api";
import { useHorsLigneStore } from "../stores/horsLigne";
import { useNotificationsStore } from "../stores/notifications";

/** Une copie plus jeune que ça ne se redemande pas au retour sur l'app. */
const FRAICHEUR_MS = 5 * 60_000;

/** Tient la copie hors ligne à jour, dans l'app du téléphone : au démarrage
 *  (toujours), au retour sur l'app et au retour du réseau (si elle a plus de
 *  cinq minutes). Une machine injoignable n'est pas une erreur : la copie
 *  d'avant reste, et sert. */
export function useCopieHorsLigne(): void {
  useEffect(() => {
    if (!dansLAppMobile()) return;
    const magasin = useHorsLigneStore.getState();
    void copieApi
      .etat()
      .then(magasin.definirCopie)
      .catch(() => undefined);
    const actualiser = (toujours: boolean) => {
      const { copie, enCours } = useHorsLigneStore.getState();
      if (enCours || (!toujours && copie && Date.now() - copie.le < FRAICHEUR_MS)) return;
      void copieApi.actualiser().catch(() => undefined);
    };
    actualiser(true);
    const surRetour = () => {
      if (document.visibilityState === "visible") actualiser(false);
    };
    const surReseau = () => actualiser(false);
    document.addEventListener("visibilitychange", surRetour);
    window.addEventListener("online", surReseau);
    return () => {
      document.removeEventListener("visibilitychange", surRetour);
      window.removeEventListener("online", surReseau);
    };
  }, []);
}

function heure(ms: number): string {
  const d = new Date(ms);
  const aujourdhui = new Date().toDateString() === d.toDateString();
  return aujourdhui
    ? d.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })
    : d.toLocaleString("fr-FR", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

/** D'où viennent les données, et de quand date la copie. Un appui la
 *  redemande à la machine, d'une traite. Dans l'app seulement. */
export function PastilleCopie({ onActualisee }: { onActualisee?: () => void }) {
  const { horsLigne, copie, enCours } = useHorsLigneStore();
  const notifier = useNotificationsStore((s) => s.notifier);
  if (!dansLAppMobile()) return null;

  const actualiser = () => {
    copieApi
      .actualiser()
      .then((c) => {
        notifier(`Copie hors ligne reçue (${(c.taille / 1_048_576).toFixed(1)} Mo).`, "succes");
        onActualisee?.();
      })
      .catch((e) => notifier(`Copie non reçue : ${String(e)}`, "erreur"));
  };

  const libelle = enCours
    ? "Copie en cours…"
    : horsLigne
      ? copie
        ? `Hors connexion · copie de ${heure(copie.le)}`
        : "Hors connexion · aucune copie"
      : copie
        ? `Copie hors ligne · ${heure(copie.le)}`
        : "Aucune copie hors ligne";

  return (
    <button
      type="button"
      onClick={actualiser}
      disabled={enCours}
      title="Récupérer toutes les données de ta machine, pour les avoir hors connexion"
      className={`flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs ${
        horsLigne ? "bg-amber-500/15 text-amber-700 dark:text-amber-300" : "bg-surface2 text-muted"
      }`}
    >
      {horsLigne ? <CloudOff className="h-3.5 w-3.5" /> : <RefreshCw className={`h-3.5 w-3.5 ${enCours ? "animate-spin" : ""}`} />}
      {libelle}
    </button>
  );
}

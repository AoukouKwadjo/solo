import { useNotificationsStore } from "../stores/notifications";
import type { TypeNotif } from "../stores/notifications";
import { TuileErreur } from "./TuileErreur";

// Texte en `text-fg` sur `bg-surface` : lisible dans les deux thèmes. Seul
// l'accent porte la couleur du type.
const ACCENT: Record<Exclude<TypeNotif, "erreur">, string> = {
  info: "border-l-indigo-500",
  succes: "border-l-emerald-500",
};

/** Pile de notifications, en haut à droite. Les erreurs prennent la forme de la
 *  tuile standard : sélectionnables, copiables, fermées à la main. */
export function Toaster() {
  const notifications = useNotificationsStore((s) => s.notifications);
  const retirer = useNotificationsStore((s) => s.retirer);

  return (
    // Au téléphone, sous la barre du haut et centrée : collée en haut, la pile
    // passait sous la barre d'état d'Android (heure, notifications).
    <div className="pointer-events-none fixed right-4 top-4 z-200 flex w-96 max-w-[calc(100vw-2rem)] flex-col gap-2 max-md:left-1/2 max-md:right-auto max-md:top-[calc(env(safe-area-inset-top)+4rem)] max-md:max-w-[calc(100vw-1.5rem)] max-md:-translate-x-1/2">
      {notifications.map((n) =>
        n.type === "erreur" ? (
          <TuileErreur
            key={n.id}
            erreur={n.message}
            onFermer={() => retirer(n.id)}
            className="pointer-events-auto shadow-lg"
          />
        ) : (
          <button
            key={n.id}
            type="button"
            onClick={() => retirer(n.id)}
            className={`pointer-events-auto border border-bord border-l-4 bg-surface px-4 py-2 text-left text-sm text-fg shadow-lg ${ACCENT[n.type]}`}
          >
            {n.message}
          </button>
        ),
      )}
    </div>
  );
}

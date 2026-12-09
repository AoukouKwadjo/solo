import { useEffect, useRef } from "react";
import { presentationApi } from "../../lib/bridge-api";

// Compter ce qui sert — tâche `intra-observation-usage`, côté client.
//
// Le cœur tient trois compteurs par déclaration. Le client ne fait que dire ce
// qui vient de se passer : ouvert, retenu, abandonné. Il ne décide de rien —
// et il n'attend jamais la réponse : compter ne doit pas ralentir l'écran qu'il
// observe.
//
// « Retenu » = gardé à l'écran plus de `RETENTION_MS`. « Abandonné » = quitté
// avant. C'est la seule interprétation que le client fait, et elle est
// déclarée en constante — pas dérivée de ce qu'elle mesure.

/** Au-delà, une chose ouverte compte comme regardée. */
export const RETENTION_MS = 4000;

type Niveau = "module" | "page" | "composant" | "vue";

/**
 * Compte l'ouverture de `cible`, puis sa rétention ou son abandon quand elle
 * change ou disparaît.
 */
export function useCompteur(niveau: Niveau, cible: string | null, projetId: number) {
  const ouvertLe = useRef<number | null>(null);

  useEffect(() => {
    if (!cible) return;
    ouvertLe.current = Date.now();
    void presentationApi.noterUsage(niveau, cible, projetId, "ouvert").catch(() => {});

    return () => {
      const depuis = ouvertLe.current ? Date.now() - ouvertLe.current : 0;
      const issue = depuis >= RETENTION_MS ? "retenu" : "abandonne";
      void presentationApi.noterUsage(niveau, cible, projetId, issue).catch(() => {});
    };
  }, [niveau, cible, projetId]);
}

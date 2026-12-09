import { useEffect, useState } from "react";

/**
 * Charge les données d'une cible.
 *
 * Volontairement minuscule : une cible ne décide rien, elle affiche. Tout ce
 * qu'il lui faut, c'est de quoi ne pas planter pendant le chargement et de quoi
 * dire ce qui s'est mal passé.
 */
export function useDonnees<T>(charger: () => Promise<T>, cles: unknown[]) {
  const [donnees, setDonnees] = useState<T | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    let vivant = true;
    charger()
      .then((d) => vivant && setDonnees(d))
      .catch((e) => vivant && setErreur(String(e)));
    return () => {
      vivant = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, cles);

  return { donnees, erreur };
}

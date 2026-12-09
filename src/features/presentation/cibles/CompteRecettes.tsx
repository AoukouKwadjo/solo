import { useEffect, useState } from "react";
import { recettesApi } from "../../../lib/bridge-api";
import type { ProprietesCible } from "../registre";
import { EnCours, EnTeteCible, Valeur } from "./commun";

// Cible `compte-recettes` — cran « partiel ».

export default function CompteRecettes({ projetId, montre }: ProprietesCible) {
  const [pretes, setPretes] = useState<number | null>(null);

  useEffect(() => {
    let vivant = true;
    (async () => {
      const recettes = await recettesApi.lister();
      const etats = await Promise.all(
        recettes.map((r) => recettesApi.etat(projetId, r.code)),
      );
      if (vivant) setPretes(etats.filter((e) => e.prete).length);
    })().catch(() => vivant && setPretes(0));
    return () => {
      vivant = false;
    };
  }, [projetId]);

  if (pretes === null) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Valeur
        nombre={pretes}
        unite={pretes === 1 ? "recette prête" : "recettes prêtes"}
        ton={pretes > 0 ? "bon" : "neutre"}
      />
    </div>
  );
}

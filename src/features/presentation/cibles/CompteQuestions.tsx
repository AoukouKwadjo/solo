import { sollicitationsApi } from "../../../lib/bridge-api";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { EnCours, EnTeteCible, Valeur } from "./commun";

// Cible `compte-questions` — le cran « partiel » du même sujet : un nombre.
//
// C'est l'illustration la plus nette de l'échelle de dégradation : même sujet,
// même données, deux coûts d'attention très différents.

export default function CompteQuestions({ projetId, montre }: ProprietesCible) {
  const { donnees } = useDonnees(
    () => sollicitationsApi.lister(projetId, "ouverte"),
    [projetId],
  );
  if (!donnees) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Valeur
        nombre={donnees.length}
        unite={donnees.length === 1 ? "question ouverte" : "questions ouvertes"}
        ton={donnees.length > 0 ? "alerte" : "bon"}
      />
    </div>
  );
}

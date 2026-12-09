import { sollicitationsApi } from "../../../lib/bridge-api";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { EnCours, EnTeteCible, Tableau } from "./commun";
import { TuileErreur } from "../../../components/TuileErreur";

// Cible `tableau-questions` — la forme brute des demandes ouvertes.

export default function TableauQuestions({ projetId, montre }: ProprietesCible) {
  const { donnees, erreur } = useDonnees(
    () => sollicitationsApi.lister(projetId, "ouverte"),
    [projetId],
  );

  if (erreur) return <TuileErreur erreur={erreur} compacte />;
  if (!donnees) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Tableau
        colonnes={["Concept", "Question", "Genre"]}
        vide="Rien à demander : tout ce qui manque a une voie de calcul."
        lignes={donnees.map((s) => [
          <span className="font-mono text-[11px]">{s.concept}</span>,
          s.libelle ?? "—",
          <span className="text-muted">{s.genre}</span>,
        ])}
      />
    </div>
  );
}

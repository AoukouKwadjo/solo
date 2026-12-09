import { memoireApi } from "../../../lib/bridge-api";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { EnCours, EnTeteCible, Tableau } from "./commun";
import { TuileErreur } from "../../../components/TuileErreur";

// Cible `tableau-memoire` — la **source** vers laquelle la synthèse mène.
//
// C'est la forme brute : exhaustive, chère en attention, et c'est très bien.
// `intra-arete-vers-le-brut` existe pour qu'on puisse toujours y revenir.

export default function TableauMemoire({ projetId, montre }: ProprietesCible) {
  const { donnees, erreur } = useDonnees(
    () => memoireApi.lister(projetId),
    [projetId],
  );

  if (erreur) return <TuileErreur erreur={erreur} compacte />;
  if (!donnees) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Tableau
        colonnes={["Concept", "Valeur", "Origine"]}
        vide="Solo ne sait encore rien de ce projet."
        lignes={donnees.map((v) => [
          <span className="font-mono text-[11px]">{v.concept}</span>,
          v.valeur,
          <span className="text-muted">{v.origine ?? "—"}</span>,
        ])}
      />
    </div>
  );
}

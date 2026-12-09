import { assetsApi } from "../../../lib/bridge-api";
import { Badge } from "../../../components/ui";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { EnCours, EnTeteCible, Tableau } from "./commun";
import { TuileErreur } from "../../../components/TuileErreur";

// Cible `tableau-assets` — la **référence** des fichiers confiés, jamais leurs
// octets (S50, décision n° 7 du projet).

function poids(octets: number): string {
  if (octets < 1024) return `${octets} o`;
  if (octets < 1024 * 1024) return `${Math.round(octets / 1024)} Ko`;
  return `${(octets / (1024 * 1024)).toFixed(1)} Mo`;
}

export default function TableauAssets({ projetId, montre }: ProprietesCible) {
  const { donnees, erreur } = useDonnees(
    () => assetsApi.lister(projetId),
    [projetId],
  );

  if (erreur) return <TuileErreur erreur={erreur} compacte />;
  if (!donnees) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Tableau
        colonnes={["Nom", "Chemin", "Poids", "État"]}
        vide="Aucun fichier confié à ce projet."
        lignes={donnees.map((a) => [
          a.nom,
          <span className="font-mono text-[11px] text-muted">{a.chemin}</span>,
          <span className="tabular-nums">{poids(a.taille)}</span>,
          <Badge color={a.etat === "au-depot" ? "success" : "gray"} size="sm">
            {a.etat}
          </Badge>,
        ])}
      />
    </div>
  );
}

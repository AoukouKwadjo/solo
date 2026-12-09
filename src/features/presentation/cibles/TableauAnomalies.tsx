import { anomaliesApi } from "../../../lib/bridge-api";
import { Badge } from "../../../components/ui";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { EnCours, EnTeteCible, Tableau } from "./commun";
import { TuileErreur } from "../../../components/TuileErreur";

// Cible `tableau-anomalies` — ce qui n'est pas entré en silence.
//
// Sa vue est déclarée **opportune seulement s'il y a des anomalies**
// (`condition_opportune`). Quand il n'y en a pas, le cœur l'écarte et le sujet
// descend à la mention : la page ne porte pas un tableau vide.

export default function TableauAnomalies({ projetId, montre }: ProprietesCible) {
  const { donnees, erreur } = useDonnees(
    () => anomaliesApi.lister(projetId),
    [projetId],
  );

  if (erreur) return <TuileErreur erreur={erreur} compacte />;
  if (!donnees) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Tableau
        colonnes={["Genre", "Sujet", "Détail"]}
        vide="Rien n'a disparu en silence."
        lignes={donnees.map((a) => [
          <Badge color="warning" size="sm">{a.genre}</Badge>,
          <span className="font-mono text-[11px]">{a.sujet ?? "—"}</span>,
          <span className="text-muted">{a.detail ?? "—"}</span>,
        ])}
      />
    </div>
  );
}

import { useProjetsStore } from "../../../stores/projects";
import { Badge } from "../../../components/ui";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { etatDepot } from "./depot";
import { EnCours, EnTeteCible, Valeur } from "./commun";

// Cible `carte-stat-depot` — l'état du dépôt en un coup d'œil.

export default function CarteStatDepot({ projetId, montre }: ProprietesCible) {
  const projet = useProjetsStore((s) =>
    s.items.find((p) => p.id === projetId),
  );
  const { donnees, erreur } = useDonnees(
    async () => (projet ? etatDepot(projet.chemin) : null),
    [projetId, projet?.chemin],
  );

  if (erreur) return <p className="text-xs text-muted italic">Pas un dépôt git.</p>;
  if (!donnees) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <div className="flex flex-wrap items-baseline gap-6">
        <Valeur
          nombre={donnees.modifies}
          unite={donnees.modifies === 1 ? "fichier modifié" : "fichiers modifiés"}
          ton={donnees.modifies > 0 ? "alerte" : "bon"}
        />
        <div className="flex items-center gap-2">
          <Badge color="indigo">{donnees.branche}</Badge>
          <span className="text-xs text-muted">
            {donnees.commits} commit{donnees.commits > 1 ? "s" : ""}
          </span>
        </div>
      </div>
    </div>
  );
}

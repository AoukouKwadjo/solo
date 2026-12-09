import { useProjetsStore } from "../../../stores/projects";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { git } from "./depot";
import { EnCours, EnTeteCible, Tableau } from "./commun";

// Cible `tableau-branches`.

export default function TableauBranches({ projetId, montre }: ProprietesCible) {
  const projet = useProjetsStore((s) =>
    s.items.find((p) => p.id === projetId),
  );
  const { donnees, erreur } = useDonnees(
    async () =>
      projet
        ? await git(
            projet.chemin,
            'git for-each-ref --sort=-committerdate --format="%(refname:short)|%(committerdate:relative)" refs/heads',
          )
        : "",
    [projetId, projet?.chemin],
  );

  if (erreur) return <p className="text-xs text-muted italic">Pas un dépôt git.</p>;
  if (donnees === null) return <EnCours />;

  const lignes = donnees
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => l.replace(/^"|"$/g, "").split("|"));

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Tableau
        colonnes={["Branche", "Dernier commit"]}
        vide="Aucune branche locale."
        lignes={lignes.map(([nom, quand]) => [
          <span className="font-mono text-[11px]">{nom}</span>,
          <span className="text-muted">{quand ?? "—"}</span>,
        ])}
      />
    </div>
  );
}

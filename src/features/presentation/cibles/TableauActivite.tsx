import { useProjetsStore } from "../../../stores/projects";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { git } from "./depot";
import { EnCours, EnTeteCible, Tableau } from "./commun";

// Cible `tableau-activite` — les derniers commits.
//
// Décision n° 10 du projet : « les tâches sont des commits git, et c'est git qui
// porte l'historique ». Solo ne réimplémente donc rien ici, il lit.

export default function TableauActivite({ projetId, montre }: ProprietesCible) {
  const projet = useProjetsStore((s) =>
    s.items.find((p) => p.id === projetId),
  );
  const { donnees, erreur } = useDonnees(
    async () =>
      projet
        ? await git(
            projet.chemin,
            'git log -12 --date=relative --format="%h|%ad|%s"',
          )
        : "",
    [projetId, projet?.chemin],
  );

  if (erreur) return <p className="text-xs text-muted italic">Pas un dépôt git.</p>;
  if (donnees === null) return <EnCours />;

  const lignes = donnees
    .split("\n")
    .map((l) => l.trim().replace(/^"|"$/g, ""))
    .filter(Boolean)
    .map((l) => l.split("|"));

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Tableau
        colonnes={["Commit", "Quand", "Sujet"]}
        vide="Aucun commit."
        lignes={lignes.map(([sha, quand, sujet]) => [
          <span className="font-mono text-[11px] text-indigo-500">{sha}</span>,
          <span className="whitespace-nowrap text-muted">{quand}</span>,
          sujet ?? "—",
        ])}
      />
    </div>
  );
}

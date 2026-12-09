import { runnerApi } from "../../../lib/bridge-api";

// Le dépôt se lit en lançant git, comme le fait déjà l'écran Git. Aucune
// nouvelle voie : `intra-module-admission` demande qu'un module règle un
// problème mieux qu'ailleurs, pas qu'il réinvente sa source de données.

export async function git(chemin: string, commande: string): Promise<string> {
  // L'agent rend `{ code, stdout, stderr }` : le convertir tel quel en texte
  // affichait « [object Object] » partout où l'on lisait le dépôt.
  const sortie = await runnerApi.executer(commande, chemin);
  return sortie.code === 0 ? sortie.stdout : "";
}

export interface EtatDepot {
  branche: string;
  modifies: number;
  commits: number;
}

export async function etatDepot(chemin: string): Promise<EtatDepot> {
  const [branche, statut, journal] = await Promise.all([
    git(chemin, "git rev-parse --abbrev-ref HEAD"),
    git(chemin, "git status --porcelain"),
    git(chemin, "git rev-list --count HEAD"),
  ]);
  return {
    branche: branche.trim() || "—",
    modifies: statut.split("\n").filter((l) => l.trim().length > 0).length,
    commits: Number(journal.trim()) || 0,
  };
}

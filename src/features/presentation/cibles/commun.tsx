import type { ReactNode } from "react";
import { Badge } from "../../../components/ui";
import type { ProprietesCible } from "../registre";

// Briques partagées par les cibles. Aucune décision ici non plus : ce sont des
// enveloppes de présentation, pas des choix de représentation.

/** Un tableau dense, forme brute par excellence. */
export function Tableau({
  colonnes,
  lignes,
  vide,
}: {
  colonnes: string[];
  lignes: ReactNode[][];
  vide: string;
}) {
  if (lignes.length === 0) {
    return <p className="text-xs text-muted italic">{vide}</p>;
  }
  return (
    <div className="overflow-x-auto">
      <table className="w-full border-collapse text-xs">
        <thead>
          <tr className="border-b border-bord text-left">
            {colonnes.map((c) => (
              <th key={c} className="px-2 py-1.5 font-semibold text-muted">
                {c}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {lignes.map((ligne, i) => (
            <tr key={i} className="border-b border-bord/50 last:border-0">
              {ligne.map((cellule, j) => (
                <td key={j} className="px-2 py-1.5 align-top text-fg">
                  {cellule}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Une valeur seule, mise en avant. Le cran « partiel » typique. */
export function Valeur({
  nombre,
  unite,
  ton = "neutre",
}: {
  nombre: number | string;
  unite: string;
  ton?: "neutre" | "alerte" | "bon";
}) {
  const couleur =
    ton === "alerte"
      ? "text-amber-600 dark:text-amber-400"
      : ton === "bon"
        ? "text-emerald-600 dark:text-emerald-400"
        : "text-fg";
  return (
    <div className="flex items-baseline gap-2">
      <span className={`text-2xl font-semibold tabular-nums ${couleur}`}>
        {nombre}
      </span>
      <span className="text-xs text-muted">{unite}</span>
    </div>
  );
}

/** Ce qu'affiche une cible qui n'a rien reçu. Jamais du vide muet. */
export function Rien({ quoi }: { quoi: string }) {
  return (
    <p className="text-xs text-muted italic">
      Aucun {quoi} pour l'instant.
    </p>
  );
}

/** L'état de chargement d'une cible. */
export function EnCours() {
  return <p className="text-xs text-muted">Chargement…</p>;
}

/**
 * L'en-tête d'un composant : le libellé du sujet, et son cran s'il a dû
 * descendre.
 *
 * Le cran est **montré** plutôt que tu : une donnée affichée partiellement doit
 * le dire, sinon l'écran ment par omission — le défaut que l'échelle de
 * dégradation existe pour supprimer.
 */
export function EnTeteCible({ montre }: Pick<ProprietesCible, "montre">) {
  return (
    <div className="mb-2 flex items-center gap-2">
      <h4 className="text-sm font-semibold text-fg">{montre.libelle}</h4>
      {montre.cran !== "plein" && (
        <Badge color="gray" size="sm" title={montre.parce_que || undefined}>
          {montre.cran}
        </Badge>
      )}
    </div>
  );
}

import { Users } from "lucide-react";

import { Badge } from "../../components/ui";
import { Markdown } from "../../components/Markdown";
import { COULEUR_VERDICT, LIBELLE_VERDICT, type Constat } from "./avis";

/** Ce que le panel de personas a dit d'un élément d'idéation — affiché sous
 *  son détail, dans l'onglet Idéation. La source reste l'audit. */
export function AvisPersonas({ avis }: { avis: Constat[] }) {
  return (
    <div className="rounded-lg border border-purple-400/40 bg-purple-500/5 p-2.5">
      <div className="mb-2 flex items-center gap-1.5 text-xs font-medium text-purple-700 dark:text-purple-300">
        <Users className="h-3.5 w-3.5" /> Avis des personas
      </div>
      <div className="space-y-3">
        {avis.map((a, i) => (
          <div key={i} className="space-y-1.5">
            <div className="flex flex-wrap items-center gap-1.5">
              {a.verdict && (
                <Badge color={COULEUR_VERDICT[a.verdict]} size="sm">
                  {LIBELLE_VERDICT[a.verdict]}
                </Badge>
              )}
              {a.personas.map((p) => (
                <Badge key={p} color="purple" size="sm">
                  {p}
                </Badge>
              ))}
            </div>
            {a.resume && <p className="text-xs text-muted">{a.resume}</p>}
            {a.items.length > 0 && (
              <ul className="space-y-1 text-sm text-fg">
                {a.items.map((it, j) => (
                  <li key={j}>
                    <Markdown>{it}</Markdown>
                  </li>
                ))}
              </ul>
            )}
            {a.recommandation && (
              <div className="text-sm text-fg">
                <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                  Pris en compte
                </p>
                <Markdown>{a.recommandation}</Markdown>
              </div>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}

/** Bilan compact d'une étape : combien d'éléments adoptés, réservés, rejetés. */
export function BilanAvis({ avis }: { avis: Constat[] }) {
  if (avis.length === 0) return null;
  const n = (v: string) => avis.filter((a) => a.verdict === v).length;
  return (
    <span
      className="flex items-center gap-1 rounded-full border border-purple-400/40 bg-purple-500/5 px-2.5 py-1 text-xs text-fg"
      title="Avis du panel de personas sur cette étape (Persona › Analyses)"
    >
      <Users className="h-3.5 w-3.5 text-purple-500" />
      <span className="text-emerald-600 dark:text-emerald-300">{n("adopte")} ✓</span>
      <span className="text-amber-600 dark:text-amber-300">{n("reserve")} ~</span>
      <span className="text-red-600 dark:text-red-300">{n("rejette")} ✗</span>
    </span>
  );
}

import { Code2 } from "lucide-react";

import { SurfaceCard } from "../../components/SurfaceCard";
// import { RenduElement } from "../connaissance/RenduElement";
import { type NoeudConnaissance } from "../connaissance/RenduElement";
import { TechnologieGraphe } from "./TechnologieGraphe";

/** Section « Technologies » de la fiche : présentation des grandes technos du
 *  projet et de leurs librairies clés. Si `.solo/stack/technologie.md` porte un
 *  front-matter `couches`, on rend le graphe à logos ; sinon on retombe sur les
 *  blocs `:::` (diagramme/table). La table de versions est toujours rendue. */
export function TechnologiesProjet({ node }: { node?: NoeudConnaissance }) {
  const couches = node?.props.couches;
  const aGraphe = Array.isArray(couches) && couches.length > 0;
  const enfants = node?.enfants ?? [];
  // Avec le graphe à logos, on masque un éventuel `diagramme` redondant ; on
  // garde le reste (notamment la table de versions).
  const blocs = aGraphe
    ? enfants.filter((e) => e.type_code !== "diagramme")
    : enfants;

  const vide = !aGraphe && blocs.length === 0;

  return (
    <SurfaceCard>
      <div className="flex items-center justify-between">
        <div>
          <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
            Stack technique
          </p>
          <h3 className="text-lg font-bold text-fg">Technologies du projet</h3>
        </div>
        <Code2 className="h-6 w-6 text-violet-500" />
      </div>

      {vide ? (
        <p className="text-sm text-muted italic">
          Aucune technologie décrite. Renseignez{" "}
          <code className="rounded bg-fg/10 px-1">.solo/stack/technologie.md</code>{" "}
          (front-matter <code className="rounded bg-fg/10 px-1">couches</code> avec logos, table de versions).
        </p>
      ) : (
        <div className="space-y-3">
          {aGraphe && <TechnologieGraphe couches={couches} />}
          {/* {blocs.map((e) => (
            <RenduElement key={e.id} noeud={e} />
          ))} */}
        </div>
      )}
    </SurfaceCard>
  );
}

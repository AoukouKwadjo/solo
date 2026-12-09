import { Suspense } from "react";
import { AlertTriangle, ChevronRight } from "lucide-react";
import { Badge, Popover, PopoverContent, PopoverTrigger } from "../../components/ui";
import { cible } from "./registre";
import type { Montre } from "./types";

// Le rendu d'un composant décidé par le cœur.
//
// Ce fichier est le seul endroit du client qui touche au registre, et il ne
// **choisit** rien : il lit un nom, charge le composant, le rend. Le cran, le
// coût, l'ordre et la raison de toute dégradation sont déjà décidés.
//
// C'est ce que `intra-composant-nomme` veut dire par « le client exécute un
// choix déjà fait ».

interface Props {
  projetId: number;
  montre: Montre;
}

export function RenduCible({ projetId, montre }: Props) {
  // Une mention n'a pas d'arbre : le cœur l'a fabriquée depuis le libellé du
  // sujet, et c'est le plancher de l'échelle. Elle s'ouvre dans un popover —
  // donc **sans quitter la page**, donc sans consommer un degré de séparation.
  if (!montre.arbre) {
    return <Mention montre={montre} />;
  }

  const Composant = cible(montre.arbre.vue.cible);

  // Une cible que ce client ne connaît pas n'est **pas** du vide : elle
  // redescend à la mention. Le masquage est aboli côté cœur ; il ne doit pas
  // revenir par la porte du client.
  if (!Composant) {
    return (
      <Mention
        montre={{
          ...montre,
          parce_que: `ce client ne sait pas rendre « ${montre.arbre.vue.cible} »`,
        }}
        inconnue
      />
    );
  }

  return (
    <section
      data-cible={montre.arbre.vue.cible}
      data-sujet={montre.sujet_code}
      className="border border-bord bg-surface2 p-4"
    >
      <Suspense fallback={<p className="text-xs text-muted">Chargement…</p>}>
        <Composant projetId={projetId} arbre={montre.arbre} montre={montre} />
      </Suspense>

      {montre.arbre.morceaux_absents.length > 0 && (
        <p className="mt-2 text-[11px] text-muted italic">
          Sans {montre.arbre.morceaux_absents.join(", ")} — facultatif, et absent.
        </p>
      )}
    </section>
  );
}

/**
 * Le plancher de l'échelle : dire que la chose existe, et comment l'ouvrir.
 *
 * Le `parce_que` est **montré**, pas tu. Une donnée qu'on ne montre pas doit
 * dire pourquoi, sinon l'écran ment par omission — le défaut exact que l'échelle
 * de dégradation existe pour supprimer.
 */
function Mention({
  montre,
  inconnue = false,
}: {
  montre: Montre;
  inconnue?: boolean;
}) {
  return (
    <Popover>
      <PopoverTrigger asChild>
        <button
          type="button"
          data-sujet={montre.sujet_code}
          className="inline-flex w-full items-center gap-2 border border-dashed border-bord bg-surface2/50 px-3 py-2 text-left text-xs text-muted transition hover:bg-fg/5 hover:text-fg"
        >
          {inconnue && <AlertTriangle className="h-3 w-3 shrink-0 text-amber-500" />}
          <span className="truncate">{montre.libelle}</span>
          <Badge color="gray" size="sm" className="ml-auto shrink-0">
            mention
          </Badge>
          <ChevronRight className="h-3 w-3 shrink-0" />
        </button>
      </PopoverTrigger>
      <PopoverContent>
        <p className="text-sm font-medium text-fg">{montre.libelle}</p>
        <p className="mt-1 text-xs text-muted">
          {montre.parce_que || "Cette chose existe et n'est pas montrée ici."}
        </p>
      </PopoverContent>
    </Popover>
  );
}

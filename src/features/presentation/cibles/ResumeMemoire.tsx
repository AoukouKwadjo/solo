import { memoireApi } from "../../../lib/bridge-api";
import { Button } from "../../../components/ui";
import { ArrowRight } from "lucide-react";
import type { ProprietesCible } from "../registre";
import { useDonnees } from "./charger";
import { EnCours, EnTeteCible } from "./commun";

// Cible `resume-memoire` — une **synthèse**, donc elle porte une arête.
//
// La règle de `intra-preference-explication` la fait passer devant le tableau à
// coût d'attention comparable. Elle n'est tenable que parce que le retour à la
// source est garanti — et ce bouton en est la matérialisation.
//
// Le cœur a déjà décidé vers quoi elle mène : `arbre.vue.cible_brut`. Le client
// ne choisit pas la destination, il l'ouvre.

export default function ResumeMemoire({ projetId, arbre, montre }: ProprietesCible) {
  const { donnees } = useDonnees(() => memoireApi.lister(projetId), [projetId]);
  if (!donnees) return <EnCours />;

  const origines = new Set(donnees.map((v) => v.origine ?? "inconnue"));

  return (
    <div>
      <EnTeteCible montre={montre} />
      <p className="text-sm leading-relaxed text-fg">
        {donnees.length === 0 ? (
          <>Rien n'est encore acquis pour ce projet.</>
        ) : (
          <>
            <strong>{donnees.length}</strong> valeur
            {donnees.length > 1 ? "s" : ""} acquise
            {donnees.length > 1 ? "s" : ""}, venue
            {origines.size > 1 ? "s" : ""} de {origines.size} origine
            {origines.size > 1 ? "s" : ""} :{" "}
            <span className="text-muted">
              {[...origines].join(", ")}
            </span>
            .
          </>
        )}
      </p>

      {arbre.vue.cible_brut && (
        <div className="mt-2">
          <Button
            size="xs"
            color="light"
            onClick={() =>
              document
                .querySelector(`[data-cible="${arbre.vue.cible_brut}"]`)
                ?.scrollIntoView({ behavior: "smooth", block: "center" })
            }
          >
            Voir la source
            <ArrowRight className="h-3 w-3" />
          </Button>
        </div>
      )}
    </div>
  );
}

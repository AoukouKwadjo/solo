import { useEffect, useState } from "react";
import { recettesApi } from "../../../lib/bridge-api";
import { Badge } from "../../../components/ui";
import type { ProprietesCible } from "../registre";
import { EnCours, EnTeteCible, Tableau } from "./commun";

// Cible `tableau-recettes` — ce qui peut être déroulé, et ce qui manque au reste.

interface Ligne {
  code: string;
  produit: string;
  prete: boolean;
  manques: number;
}

export default function TableauRecettes({ projetId, montre }: ProprietesCible) {
  const [lignes, setLignes] = useState<Ligne[] | null>(null);

  useEffect(() => {
    let vivant = true;
    (async () => {
      const recettes = await recettesApi.lister();
      const etats = await Promise.all(
        recettes.map(async (r) => {
          const etat = await recettesApi.etat(projetId, r.code);
          return {
            code: r.code,
            produit: r.produit,
            prete: etat.prete,
            manques: etat.manquants.length,
          };
        }),
      );
      if (vivant) setLignes(etats);
    })().catch(() => vivant && setLignes([]));
    return () => {
      vivant = false;
    };
  }, [projetId]);

  if (!lignes) return <EnCours />;

  return (
    <div>
      <EnTeteCible montre={montre} />
      <Tableau
        colonnes={["Recette", "Produit", "État"]}
        vide="Aucune recette déclarée."
        lignes={lignes.map((l) => [
          <span className="font-mono text-[11px]">{l.code}</span>,
          <span className="text-muted">{l.produit}</span>,
          l.prete ? (
            <Badge color="success" size="sm">prête</Badge>
          ) : (
            <Badge color="gray" size="sm">
              {l.manques} manque{l.manques > 1 ? "s" : ""}
            </Badge>
          ),
        ])}
      />
    </div>
  );
}

import type { ReactNode } from "react";
import { Suspense } from "react";
import { Card } from "../../../components/ui";
import type { Montre } from "../../presentation/types";
import { cible } from "../../presentation/registre";

// Rendre une **cible** de la couche de présentation dans un onglet de module.
//
// C'est le pont entre les deux : les modules sont déclarés en dur ici, mais ce
// qu'ils affichent reste les composants écrits pour `intrafassage`. Rien n'est
// dupliqué, et le jour où la couche reprendra la main, seuls les onglets
// disparaîtront — pas les composants.

/** Un `Montre` minimal : ces onglets décident du cran, il n'est pas résolu. */
function montre(sujet: string, libelle: string): Montre {
  return {
    sujet_code: sujet,
    cran: "plein",
    arbre: null,
    libelle,
    parce_que: "",
    charge: 0,
  };
}

/** Rend une cible du registre par son nom. */
export function Cible({
  nom,
  projetId,
  sujet,
  libelle,
}: {
  nom: string;
  projetId: number;
  sujet: string;
  libelle: string;
}) {
  const Composant = cible(nom);
  if (!Composant) {
    return (
      <p className="text-xs text-muted italic">
        Ce client ne sait pas rendre « {nom} ».
      </p>
    );
  }
  const m = montre(sujet, libelle);
  // `arbre` n'est pas résolu ici : les cibles ne lisent que `vue.cible_brut`,
  // et aucune de celles utilisées par ces onglets n'en a besoin.
  const arbre = {
    sujet_code: sujet,
    vue: {
      id: 0,
      uid: "",
      sujet_code: sujet,
      genre: "",
      cible: nom,
      cout_rendu: 0,
      cout_attention: 0,
      projet_id: null,
      capacite_requise: null,
      moment_opportun: null,
      condition_opportune: null,
      sujet_opportun: null,
      synthese: false,
      cible_brut: null,
      cran: "plein" as const,
      actif: true,
    },
    couts: { rendu: 0, attention: 0 },
    morceaux: [],
    morceaux_absents: [],
    selection: null,
  };

  return (
    <Suspense fallback={<p className="text-xs text-muted">Chargement…</p>}>
      <Composant projetId={projetId} arbre={arbre} montre={m} />
    </Suspense>
  );
}

/** Un bloc d'onglet : une surface encadrée, comme un composant de page.
 *
 *  Règle du produit : « chaque truc affiché dans la fenêtre est dans une card
 *  ou une section blanche ». `Card` existe déjà (`src/components/ui/card.tsx`,
 *  utilisée par `SurfaceCard` ailleurs dans l'app) — `Bloc` n'est qu'un alias
 *  au padding réglé pour les onglets, pas une seconde implémentation. */
export function Bloc({ children }: { children: ReactNode }) {
  return <Card classeContenu="p-4">{children}</Card>;
}

/** La pile verticale d'un onglet. */
export function Pile({ children }: { children: ReactNode }) {
  return <div className="space-y-3 p-4">{children}</div>;
}

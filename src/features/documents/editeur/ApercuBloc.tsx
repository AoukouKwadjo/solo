import { useEffect, useState } from "react";

import { notesApi } from "../../../lib/bridge-api";
import type { NoeudApercu } from "../../../types";
import { RenduElement, type NoeudConnaissance } from "../../connaissance/RenduElement";

// Un même bloc s'affiche souvent plusieurs fois (le curseur entre, ressort) :
// son analyse ne se demande qu'une fois par texte.
const cache = new Map<string, Promise<NoeudApercu[]>>();

function analyser(texte: string): Promise<NoeudApercu[]> {
  let p = cache.get(texte);
  if (!p) {
    p = notesApi.analyser([texte]).then((r) => r[0] ?? []);
    p.catch(() => cache.delete(texte));
    if (cache.size > 200) cache.clear();
    cache.set(texte, p);
  }
  return p;
}

let suivant = -1;
function versNoeud(n: NoeudApercu): NoeudConnaissance {
  return {
    // Des identités négatives : jamais confondues avec un élément en base.
    id: suivant--,
    type_code: n.type_code,
    cle: n.cle,
    props: n.props ?? {},
    corps: n.corps,
    enfants: n.enfants.map(versNoeud),
  };
}

/** Le rendu d'un bloc `:::` tel que Solo le comprendra une fois enregistré :
 *  analysé par le parseur de l'ingestion, rendu par le composant des pages. */
export function ApercuBloc({ texte, type }: { texte: string; type: string }) {
  const [noeuds, setNoeuds] = useState<NoeudConnaissance[] | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    let vivant = true;
    analyser(texte)
      .then((r) => vivant && setNoeuds(r.map(versNoeud)))
      .catch((e) => vivant && setErreur(String(e)));
    return () => {
      vivant = false;
    };
  }, [texte]);

  if (erreur) {
    return (
      <div className="border border-dashed border-amber-400 p-2 text-xs text-muted">
        <span className="font-semibold text-amber-600">{type}</span> — aperçu indisponible ({erreur.slice(0, 120)}).
        Cliquer pour éditer le texte.
      </div>
    );
  }
  if (noeuds === null) {
    return <div className="p-2 text-xs text-muted">Aperçu du bloc {type}…</div>;
  }
  if (noeuds.length === 0) {
    return <div className="border border-dashed border-bord p-2 text-xs text-muted">Bloc {type} vide.</div>;
  }
  return (
    <div className="space-y-2">
      {noeuds.map((n) => (
        <RenduElement key={n.id} noeud={n} />
      ))}
    </div>
  );
}

import { createContext, useContext, useState } from "react";
import { Pencil } from "lucide-react";

import { Button } from "../../components/ui";
import { surMachine } from "../../lib/mode-client";
import { extraire, remplacer, type Extrait, type Portee } from "./edition-fiche";

/** Ce que la fiche donne à ses sections pour qu'elles se modifient : le texte
 *  actuel de `.solo/fiche.md` (`null` : on regarde une ancienne version, ou la
 *  fiche n'a jamais été relue — rien ne se modifie) et le moyen de l'écrire. */
export interface EditionFiche {
  texte: string | null;
  enregistrer: (nouveau: string) => Promise<void>;
}

export const ContexteEditionFiche = createContext<EditionFiche | null>(null);

/** La source qu'une section montre : la première des portées que le fichier
 *  contient (une fiche en prose n'a pas de bloc `probleme`, son problème vit
 *  dans un `analyse`). */
export function useExtrait(portees: Portee[] | undefined): Extrait | null {
  const ctx = useContext(ContexteEditionFiche);
  if (!ctx?.texte || !portees) return null;
  for (const p of portees) {
    const e = extraire(ctx.texte, p);
    if (e) return e;
  }
  return null;
}

/** Le petit crayon d'une section. */
export function BoutonCrayon({ actif, onClick, titre = "Modifier la source" }: { actif: boolean; onClick: () => void; titre?: string }) {
  return (
    <button
      type="button"
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      title={titre}
      aria-label={titre}
      aria-pressed={actif}
      className={`flex h-7 w-7 shrink-0 items-center justify-center rounded text-muted transition hover:bg-fg/10 hover:text-fg ${actif ? "bg-indigo-500/15 text-indigo-600" : ""}`}
    >
      <Pencil className="h-3.5 w-3.5" />
    </button>
  );
}

/** La section devenue champ : le code de la connaissance, tel qu'il est dans
 *  `.solo/fiche.md`, modifiable. Enregistrer réécrit le fichier autour de ces
 *  lignes seulement — au téléphone, la réécriture est proposée à la machine. */
export function EditeurSource({ extrait, onFin }: { extrait: Extrait; onFin: () => void }) {
  const ctx = useContext(ContexteEditionFiche);
  const [valeur, setValeur] = useState(extrait.source);
  const [enCours, setEnCours] = useState(false);
  if (!ctx?.texte) return null;
  const base = ctx.texte;
  const lignes = Math.min(Math.max(valeur.split("\n").length + 1, 6), 30);

  const enregistrer = async () => {
    setEnCours(true);
    try {
      await ctx.enregistrer(remplacer(base, extrait, valeur));
      onFin();
    } finally {
      setEnCours(false);
    }
  };

  return (
    <div className="space-y-2">
      <textarea
        value={valeur}
        onChange={(e) => setValeur(e.target.value)}
        rows={lignes}
        spellCheck={false}
        autoCapitalize="off"
        autoCorrect="off"
        className="w-full resize-y rounded-md border border-bord bg-surface p-3 font-mono text-xs leading-relaxed text-fg outline-none focus:border-indigo-400"
      />
      <div className="flex flex-wrap items-center gap-2">
        <p className="min-w-0 flex-1 text-[11px] text-muted max-md:basis-full">
          La source de cette section dans <code>.solo/fiche.md</code> (syntaxe <code>::: bloc</code>).{" "}
          {surMachine()
            ? "Le reste du fichier ne bouge pas."
            : "Proposé à ta machine : la fiche change quand tu confirmes devant elle."}
        </p>
        <Button color="light" size="xs" onClick={onFin}>
          Annuler
        </Button>
        <Button color="indigo" size="xs" disabled={enCours || valeur === extrait.source} onClick={() => void enregistrer()}>
          {surMachine() ? "Enregistrer" : "Proposer à ma machine"}
        </Button>
      </div>
    </div>
  );
}

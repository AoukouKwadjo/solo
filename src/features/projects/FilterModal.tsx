import { useEffect, useMemo } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";

import { useProjetsStore } from "../../stores/projects";
import {
  ANCIENNETE_LABEL,
  ANCIENNETES,
  filtresVides,
  nbFiltresStructures,
  type Anciennete,
  type Filtres,
} from "./filtres-ui";

interface Props {
  filtres: Filtres;
  onChanger: (f: Filtres) => void;
  onFermer: () => void;
}

/** Modale de filtres structurés (bureau et téléphone) : chips cochables par
 *  type / tag / ancienneté, cumulés (ET entre groupes, OU au sein d'un groupe) et
 *  combinés à la recherche. Types et tags sont dérivés des projets présents. */
export function FilterModal({ filtres, onChanger, onFermer }: Props) {
  const items = useProjetsStore((s) => s.items);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onFermer();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onFermer]);

  const { types, tags } = useMemo(() => {
    const actifs = items.filter((p) => p.etat !== "archive");
    const types = [...new Set(actifs.map((p) => p.type).filter(Boolean))].sort();
    const parId = new Map<number, string>();
    for (const p of actifs) for (const t of p.tags) parId.set(t.id, t.libelle);
    const tags = [...parId.entries()].sort((a, b) => a[1].localeCompare(b[1]));
    return { types: types as string[], tags };
  }, [items]);

  const bascule = <T,>(ensemble: Set<T>, valeur: T): Set<T> => {
    const copie = new Set(ensemble);
    if (copie.has(valeur)) copie.delete(valeur);
    else copie.add(valeur);
    return copie;
  };

  const nb = nbFiltresStructures(filtres);

  return createPortal(
    <div className="fixed inset-0 z-200 flex items-center justify-center p-6">
      {/* Fond assombri : clic pour fermer. */}
      <div className="absolute inset-0 bg-black/40" onClick={onFermer} />

      <div className="relative w-full max-w-md border border-bord bg-surface p-5 shadow-2xl backdrop-blur-md">
        <div className="mb-4 flex items-center justify-between">
          <h2 className="text-sm font-semibold text-fg">Filtres</h2>
          <button
            type="button"
            onClick={onFermer}
            title="Fermer"
            className="p-1 text-muted transition hover:text-fg"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4">
          {types.length > 0 && (
            <Groupe titre="Type">
              {types.map((type) => (
                <Chip
                  key={type}
                  actif={filtres.types.has(type)}
                  onClick={() =>
                    onChanger({ ...filtres, types: bascule(filtres.types, type) })
                  }
                >
                  {type}
                </Chip>
              ))}
            </Groupe>
          )}

          {tags.length > 0 && (
            <Groupe titre="Tag">
              {tags.map(([id, libelle]) => (
                <Chip
                  key={id}
                  actif={filtres.tags.has(id)}
                  onClick={() =>
                    onChanger({ ...filtres, tags: bascule(filtres.tags, id) })
                  }
                >
                  {libelle}
                </Chip>
              ))}
            </Groupe>
          )}

          <Groupe titre="Activité">
            {ANCIENNETES.map((a) => (
              <Chip
                key={a}
                actif={filtres.anciennetes.has(a)}
                onClick={() =>
                  onChanger({
                    ...filtres,
                    anciennetes: bascule<Anciennete>(filtres.anciennetes, a),
                  })
                }
              >
                {ANCIENNETE_LABEL[a]}
              </Chip>
            ))}
          </Groupe>
        </div>

        <div className="mt-5 flex items-center justify-between border-t border-bord pt-3">
          <button
            type="button"
            disabled={nb === 0}
            onClick={() =>
              onChanger({ ...filtresVides(), recherche: filtres.recherche })
            }
            className="text-xs text-muted transition enabled:hover:text-fg disabled:opacity-40"
          >
            Tout effacer
          </button>
          <button
            type="button"
            onClick={onFermer}
            className="bg-fg px-3 py-1.5 text-xs font-semibold text-bg transition hover:opacity-90"
          >
            {nb > 0 ? `Appliquer (${nb})` : "Fermer"}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

function Groupe({
  titre,
  children,
}: {
  titre: string;
  children: React.ReactNode;
}) {
  return (
    <div>
      <p className="mb-1.5 text-[10px] font-semibold tracking-wide text-muted uppercase">
        {titre}
      </p>
      <div className="flex flex-wrap gap-1.5">{children}</div>
    </div>
  );
}

function Chip({
  actif,
  onClick,
  children,
}: {
  actif: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`rounded-full px-2.5 py-1 text-xs transition ${
        actif
          ? "bg-fg text-bg"
          : "bg-fg/10 text-fg/80 hover:bg-fg/20 hover:text-fg"
      }`}
    >
      {children}
    </button>
  );
}

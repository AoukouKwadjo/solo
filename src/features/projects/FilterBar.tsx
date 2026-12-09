import { Search, SlidersHorizontal, X } from "lucide-react";

interface Props {
  recherche: string;
  onRechercheChange: (valeur: string) => void;
  /** Nombre de filtres structurés actifs (badge sur le bouton). */
  nbFiltres: number;
  onOuvrirFiltres: () => void;
}

/** Groupe recherche + bouton filtres, aligné à droite de la ligne des dossiers.
 *  Le champ filtre sur le descriptif (nom, type, tag) ; le bouton à
 *  icône (sans label) ouvre la modale des filtres structurés. */
export function FilterBar({
  recherche,
  onRechercheChange,
  nbFiltres,
  onOuvrirFiltres,
}: Props) {
  return (
    <div className="flex items-center gap-1.5">
      <div className="relative">
        <Search className="pointer-events-none absolute top-1/2 left-2.5 h-4 w-4 -translate-y-1/2 text-muted" />
        <input
          value={recherche}
          onChange={(e) => onRechercheChange(e.target.value)}
          placeholder="Rechercher…"
          className="w-56 border border-bord bg-surface/70 py-1.5 pr-8 pl-8 text-sm text-fg outline-none backdrop-blur-md focus:border-fg/40"
        />
        {recherche && (
          <button
            type="button"
            onClick={() => onRechercheChange("")}
            title="Effacer la recherche"
            className="absolute top-1/2 right-2 -translate-y-1/2 text-muted transition hover:text-fg"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        )}
      </div>

      <button
        type="button"
        onClick={onOuvrirFiltres}
        title="Filtres"
        className={`relative flex h-8 w-8 items-center justify-center border transition ${
          nbFiltres > 0
            ? "border-fg/40 bg-fg text-bg"
            : "border-bord bg-surface/70 text-fg backdrop-blur-md hover:border-fg/40"
        }`}
      >
        <SlidersHorizontal className="h-4 w-4" />
        {nbFiltres > 0 && (
          <span className="absolute -top-1.5 -right-1.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-sky-500 px-1 text-[10px] font-semibold text-white">
            {nbFiltres}
          </span>
        )}
      </button>
    </div>
  );
}

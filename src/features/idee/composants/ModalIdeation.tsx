import { useEffect } from "react";
import { createPortal } from "react-dom";
import { Calendar, Layers, X } from "lucide-react";

import { BranchesChoix, type GroupeChoix } from "../../../components/ChoixFeuille";
import { useGlisserPourFermer } from "../../../components/ui/glisser";

import { useCompact } from "../../../lib/mode-client";
import { useIdeationStore } from "../../../stores/ideation";

/** Résumé d'une idéation présente dans le projet (dérivé du front-matter des
 *  fichiers `.solo/idee/`). */
export interface ResumeIdeation {
  nom: string;
  /** Date la plus récente rattachée à cette idéation (`""` si aucune). */
  date: string;
  /** Nombre d'éléments racines portant cette idéation. */
  elements: number;
}

// Un sélecteur de l'en-tête (diagramme, thème…) que le client mobile range
// dans cette modale, sous l'idéation courante, plutôt que dans une barre où il
// débordait.
export type { GroupeChoix };

interface Props {
  projetId: number;
  ideations: ResumeIdeation[];
  /** Mobile seulement : les choix de l'étape, en arbre sous l'idéation
   *  courante. Le bureau garde ses sélecteurs dans l'en-tête. */
  choix?: GroupeChoix[];
}

/** Modal de choix d'idéation : regroupe les éléments d'une même idéation. Le
 *  choix filtre TOUS les onglets de la fenêtre Idée (via le store). Un filtre par
 *  date réduit la liste des idéations proposées. */
export function ModalIdeation({ projetId, ideations, choix = [] }: Props) {
  const mobile = useCompact();
  const arbre = mobile ? choix.filter((g) => g.options.length > 0) : [];
  const ouverte = useIdeationStore((s) => s.modalOuverte[projetId] ?? false);
  const courante = useIdeationStore((s) => s.courante[projetId] ?? "");
  const dateDe = useIdeationStore((s) => s.dateDe[projetId] ?? "");
  const dateA = useIdeationStore((s) => s.dateA[projetId] ?? "");
  const fermer = useIdeationStore((s) => s.fermerModal);
  const choisir = useIdeationStore((s) => s.choisirIdeation);
  const choisirDateDe = useIdeationStore((s) => s.choisirDateDe);
  const choisirDateA = useIdeationStore((s) => s.choisirDateA);

  useEffect(() => {
    if (!ouverte) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") fermer(projetId);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [ouverte, projetId, fermer]);
  const glisser = useGlisserPourFermer(() => fermer(projetId), mobile);

  // Filtre inclusif par intervalle de dates (bornes optionnelles ; comparaison
  // lexicographique valide car dates ISO AAAA-MM-JJ). Une idéation sans date
  // n'est écartée que si une borne est posée.
  const visibles = ideations.filter((i) => {
    if (dateDe && (!i.date || i.date < dateDe)) return false;
    if (dateA && (!i.date || i.date > dateA)) return false;
    return true;
  });

  if (!ouverte) return null;

  return createPortal(
    // Mobile : une feuille en bas d'écran, comme le détail d'un nœud.
    <div
      className={`fixed inset-0 z-200 flex justify-center ${
        mobile ? "items-end" : "items-center p-6"
      }`}
    >
      <div className="absolute inset-0 bg-black/40" onClick={() => fermer(projetId)} />

      <div
        className={
          mobile
            ? "arrondi relative flex max-h-[85dvh] w-full animate-[feuille_200ms_ease-out] flex-col rounded-t-2xl border border-bord bg-surface p-4 pb-[max(1rem,env(safe-area-inset-bottom))] shadow-2xl"
            : "relative w-full max-w-md border border-bord bg-surface p-5 shadow-2xl backdrop-blur-md"
        }
        style={glisser.style}
      >
        <div {...glisser.poignee}>
        {mobile && (
          <div aria-hidden className="arrondi mx-auto -mt-1 mb-3 h-1.5 w-10 shrink-0 rounded-full bg-fg/20" />
        )}
        <div className="mb-4 flex items-center justify-between">
          <h2 className="flex items-center gap-2 text-sm font-semibold text-fg">
            <Layers className="h-4 w-4 text-amber-500" /> Idéations
          </h2>
          <button
            type="button"
            onClick={() => fermer(projetId)}
            title="Fermer"
            className="p-1 text-muted transition hover:text-fg"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        </div>

        {ideations.length === 0 ? (
          <p className="py-6 text-center text-sm text-muted">
            Aucune idéation. Lance{" "}
            <code className="rounded bg-fg/10 px-1">/solo-ideation &lt;nom&gt;</code>{" "}
            dans le projet, puis « Synchroniser ».
          </p>
        ) : (
          <>
            {/* Filtre par intervalle de dates (de – à) de la LISTE des idéations. */}
            <div className="mb-3 flex flex-wrap items-center gap-2 text-xs text-muted">
              <Calendar className="h-3.5 w-3.5 shrink-0" />
              <label className="flex items-center gap-1">
                <span>De</span>
                <input
                  type="date"
                  value={dateDe}
                  max={dateA || undefined}
                  onChange={(e) => choisirDateDe(projetId, e.target.value)}
                  className="border border-bord bg-surface2 px-2 py-1 text-fg outline-none focus:border-fg/40"
                />
              </label>
              <label className="flex items-center gap-1">
                <span>à</span>
                <input
                  type="date"
                  value={dateA}
                  min={dateDe || undefined}
                  onChange={(e) => choisirDateA(projetId, e.target.value)}
                  className="border border-bord bg-surface2 px-2 py-1 text-fg outline-none focus:border-fg/40"
                />
              </label>
              {(dateDe || dateA) && (
                <button
                  type="button"
                  onClick={() => {
                    choisirDateDe(projetId, "");
                    choisirDateA(projetId, "");
                  }}
                  className="text-muted underline transition hover:text-fg"
                >
                  effacer
                </button>
              )}
            </div>

            <ul className={`space-y-1 overflow-y-auto ${mobile ? "min-h-0 flex-1 overscroll-contain" : "max-h-80"}`}>
              {/* « Toutes » = pas de filtre d'idéation. */}
              <li>
                <button
                  type="button"
                  onClick={() => {
                    choisir(projetId, "");
                    // En arbre, choisir l'idéation déplie ses choix : on reste.
                    if (arbre.length === 0) fermer(projetId);
                  }}
                  className={`flex w-full items-center justify-between border px-3 py-2 text-left text-sm transition ${
                    courante === ""
                      ? "border-amber-500 bg-amber-500/10 text-fg"
                      : "border-bord text-fg hover:border-fg/40"
                  }`}
                >
                  <span className="font-semibold">Toutes les idéations</span>
                </button>
                {courante === "" && <BranchesChoix imbrique groupes={arbre} onChoisi={() => fermer(projetId)} />}
              </li>

              {visibles.map((i) => (
                <li key={i.nom}>
                  <button
                    type="button"
                    onClick={() => {
                      choisir(projetId, i.nom);
                      if (arbre.length === 0) fermer(projetId);
                    }}
                    className={`flex w-full items-center justify-between border px-3 py-2 text-left text-sm transition ${
                      courante === i.nom
                        ? "border-amber-500 bg-amber-500/10 text-fg"
                        : "border-bord text-fg hover:border-fg/40"
                    }`}
                  >
                    <span className="min-w-0">
                      <span className="block truncate font-semibold">{i.nom}</span>
                      <span className="text-xs text-muted">
                        {i.elements} élément{i.elements > 1 ? "s" : ""}
                      </span>
                    </span>
                    {i.date && (
                      <span className="ml-2 shrink-0 text-xs text-muted">
                        {i.date}
                      </span>
                    )}
                  </button>
                  {courante === i.nom && (
                    <BranchesChoix imbrique groupes={arbre} onChoisi={() => fermer(projetId)} />
                  )}
                </li>
              ))}
              {visibles.length === 0 && (
                <li className="px-3 py-2 text-xs text-muted italic">
                  Aucune idéation sur cette période.
                </li>
              )}
            </ul>
          </>
        )}
      </div>
    </div>,
    document.body,
  );
}

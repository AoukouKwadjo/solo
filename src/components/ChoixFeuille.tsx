import { useEffect, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown, SlidersHorizontal, X } from "lucide-react";
import { useGlisserPourFermer } from "./ui/glisser";

// Les sélecteurs d'un en-tête de page, version téléphone.
//
// Au bureau, une page de diagramme aligne ses `<select>` sur la ligne de son
// titre. Sur 390 px, deux sélecteurs suffisent à pousser le reste hors de
// l'écran. Le client mobile les remplace par **un seul bouton**, qui affiche le
// choix le plus précis en cours, et ouvre une **feuille** listant les options.

/** Un sélecteur : son titre, la valeur courante, les options. Une option de
 *  valeur `""` est le « tous » du groupe : elle ne s'affiche pas sur le bouton. */
export interface GroupeChoix {
  titre: string;
  courant: string;
  options: { valeur: string; libelle: string }[];
  choisir: (valeur: string) => void;
}

/** Le libellé du choix le plus précis : celui du dernier groupe dont la valeur
 *  courante n'est pas le « tous ». `null` s'il n'y en a aucun. */
export function libelleChoix(groupes: GroupeChoix[]): string | null {
  for (const g of [...groupes].reverse()) {
    if (g.courant === "") continue;
    const o = g.options.find((x) => x.valeur === g.courant);
    if (o) return o.libelle;
  }
  return null;
}

/** Une feuille qui monte du bas de l'écran, montée dans `body` : aucun ancêtre
 *  (zone qui défile, figure zoomée) ne peut la déplacer ni lui voler le geste. */
export function FeuilleBas({
  titre,
  onFermer,
  children,
  fermerAuVoile = true,
}: {
  titre: ReactNode;
  onFermer: () => void;
  children: ReactNode;
  fermerAuVoile?: boolean;
}) {
  useEffect(() => {
    const surTouche = (e: KeyboardEvent) => e.key === "Escape" && onFermer();
    window.addEventListener("keydown", surTouche);
    return () => window.removeEventListener("keydown", surTouche);
  }, [onFermer]);

  const glisser = useGlisserPourFermer(onFermer);
  return createPortal(
    <div className="fixed inset-0 z-200 flex items-end">
      <div
        aria-hidden
        className="absolute inset-0 bg-black/40"
        onClick={fermerAuVoile ? onFermer : undefined}
      />
      <div
        role="dialog"
        className="arrondi relative flex max-h-[85dvh] w-full animate-[feuille_200ms_ease-out] flex-col rounded-t-2xl border border-bord bg-surface pb-[env(safe-area-inset-bottom)] shadow-2xl"
        style={glisser.style}
      >
        <div {...glisser.poignee} className="shrink-0">
        <div aria-hidden className="arrondi mx-auto mt-2 h-1.5 w-10 shrink-0 rounded-full bg-fg/20" />
        <div className="flex shrink-0 items-center gap-2 border-b border-bord px-4 py-3">
          <div className="min-w-0 flex-1 truncate text-sm font-semibold text-fg">{titre}</div>
          <button
            type="button"
            onClick={onFermer}
            aria-label="Fermer"
            className="flex h-9 w-9 shrink-0 items-center justify-center text-muted active:bg-fg/10"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 py-3">
          {children}
        </div>
      </div>
    </div>,
    document.body,
  );
}

/** Les options de plusieurs groupes, en liste. `accent` colore le choix actif. */
export function BranchesChoix({
  groupes,
  onChoisi,
  accent = "amber",
  imbrique = false,
}: {
  groupes: GroupeChoix[];
  onChoisi: () => void;
  accent?: "amber" | "violet";
  /** Sous un élément d'une liste (l'idéation courante) : décalé, filet à gauche. */
  imbrique?: boolean;
}) {
  if (groupes.length === 0) return null;
  const teinte =
    accent === "violet"
      ? { fond: "bg-violet-500/10", coche: "text-violet-500", filet: "border-violet-500/40" }
      : { fond: "bg-amber-500/10", coche: "text-amber-500", filet: "border-amber-500/40" };
  return (
    <div className={`space-y-3 ${imbrique ? `mt-1 ml-4 border-l-2 py-1 pl-3 ${teinte.filet}` : ""}`}>
      {groupes.map((g) => (
        <div key={g.titre}>
          <p className="mb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">
            {g.titre}
          </p>
          <ul className="space-y-0.5">
            {g.options.map((o) => {
              const actif = o.valeur === g.courant;
              return (
                <li key={o.valeur}>
                  <button
                    type="button"
                    onClick={() => {
                      g.choisir(o.valeur);
                      onChoisi();
                    }}
                    className={`flex w-full items-center gap-2 px-2 py-2 text-left text-sm transition ${
                      actif ? `${teinte.fond} font-semibold text-fg` : "text-fg active:bg-fg/10"
                    }`}
                  >
                    <span className="min-w-0 flex-1 [overflow-wrap:anywhere]">{o.libelle}</span>
                    {actif && <Check className={`h-4 w-4 shrink-0 ${teinte.coche}`} />}
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      ))}
    </div>
  );
}

/** Le bouton unique de l'en-tête mobile, et sa feuille. */
export function ChoixMobile({
  titre,
  groupes,
  defaut,
  accent = "amber",
  pied,
}: {
  titre: string;
  groupes: GroupeChoix[];
  /** Ce que dit le bouton quand rien n'est choisi. */
  defaut: string;
  accent?: "amber" | "violet";
  /** Une précision sous les options (l'origine d'un corpus…). */
  pied?: ReactNode;
}) {
  const [ouvert, setOuvert] = useState(false);
  // Un groupe d'une seule option reste utile s'il y a d'autres groupes (choisir
  // entre « décidés » et « dérivés ») ; s'il n'y a qu'une option en tout, il
  // n'y a rien à choisir.
  const utiles = groupes.filter((g) => g.options.length > 0);
  if (utiles.reduce((n, g) => n + g.options.length, 0) < 2) return null;
  const libelle = libelleChoix(utiles) ?? defaut;
  return (
    <>
      <button
        type="button"
        onClick={() => setOuvert(true)}
        title={titre}
        className="arrondi flex max-w-52 min-w-0 items-center gap-1.5 rounded-full border border-bord bg-surface2 px-3 py-1 text-xs text-fg"
      >
        <SlidersHorizontal className="h-3.5 w-3.5 shrink-0 text-muted" />
        <span className="truncate font-semibold">{libelle}</span>
        <ChevronDown className="h-3.5 w-3.5 shrink-0 text-muted" />
      </button>
      {ouvert && (
        <FeuilleBas titre={titre} onFermer={() => setOuvert(false)}>
          <BranchesChoix groupes={utiles} accent={accent} onChoisi={() => setOuvert(false)} />
          {pied && <div className="mt-4 border-t border-bord pt-3 text-xs text-muted">{pied}</div>}
        </FeuilleBas>
      )}
    </>
  );
}

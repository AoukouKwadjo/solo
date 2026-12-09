import { useSyncExternalStore, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { cn } from "../../lib/cn";
import { Button } from "./button";
import { useGlisserPourFermer } from "./glisser";

// Le panneau de détail d'un nœud de diagramme.
//
// Règle du produit : quand un clic sur un item de graphe a un détail à montrer,
// il apparaît dans une sidebar **à gauche**, et cette sidebar ne se ferme QUE
// par son bouton close — jamais par un clic sur l'overlay, jamais par Échap.
// Et elle ne cache JAMAIS le diagramme : elle prend sa place dans le flux
// (flex), le diagramme se redimensionne autour d'elle — ce n'est pas un
// panneau flottant par-dessus.
//
// C'est pourquoi ce n'est pas `Dialog` (Radix) : `Dialog` est modal, flottant,
// et se ferme au premier geste extérieur — l'inverse de ce qu'on veut ici.
//
// Coins carrés (règle globale de l'app, `index.css`) : pas de classe `arrondi`.
//
// ## Sur un écran étroit (< 768 px)
//
// La règle « en flux, jamais par-dessus » suppose de la place à côté du
// diagramme : sur un téléphone, 480 px de panneau sortaient de l'écran. Il y
// devient une **feuille** qui monte du bas, par-dessus un voile — le voile ne
// ferme rien. Elle se ferme par son bouton, ou en la tirant vers le bas par sa
// poignée ou son en-tête (`useGlisserPourFermer`).
//
// La feuille est alors montée dans `body` (portail) : rendue sur place, elle
// restait la descendante d'une zone qui défile, voire d'une figure zoomée
// (`transform`), qui pouvait la déplacer ou lui prendre le geste. Son corps
// garde le défilement pour lui (`overscroll-contain`).

const ETROIT = "(max-width: 767px)";
const ecouterEtroit = (rappel: () => void) => {
  const m = window.matchMedia(ETROIT);
  m.addEventListener("change", rappel);
  return () => m.removeEventListener("change", rappel);
};
const estEtroit = () => window.matchMedia(ETROIT).matches;

export interface DetailPanelProps {
  ouvert: boolean;
  onFermer: () => void;
  titre: ReactNode;
  sousTitre?: ReactNode;
  children: ReactNode;
  className?: string;
}

export function DetailPanel({
  ouvert,
  onFermer,
  titre,
  sousTitre,
  children,
  className,
}: DetailPanelProps) {
  const etroit = useSyncExternalStore(ecouterEtroit, estEtroit);
  const glisser = useGlisserPourFermer(onFermer, etroit);
  if (!ouvert) return null;
  const panneau = (
    <>
    <div aria-hidden className="fixed inset-0 z-40 bg-black/40 md:hidden" />
    <div
      role="dialog"
      className={cn(
        // Téléphone : une feuille en bas d'écran, coins du haut arrondis
        // (`arrondi` lève la règle des coins carrés pour elle seule).
        "arrondi fixed inset-x-0 bottom-0 z-50 flex max-h-[85dvh] animate-[feuille_200ms_ease-out] flex-col rounded-t-2xl border border-bord bg-surface pb-[env(safe-area-inset-bottom)] shadow-2xl",
        "md:static md:z-auto md:max-h-none md:w-120 md:shrink-0 md:animate-none md:rounded-none md:pb-0",
        className,
      )}
      style={glisser.style}
    >
      {/* La poignée et l'en-tête : tirés vers le bas, ils ferment la feuille. */}
      <div {...glisser.poignee} className="shrink-0">
      <div aria-hidden className="arrondi mx-auto mt-2 h-1.5 w-10 shrink-0 rounded-full bg-fg/20 md:hidden" />
      <div className="flex shrink-0 items-start gap-2 border-b border-bord px-4 py-3">
        <div className="min-w-0 flex-1">
          <h3 className="truncate text-sm font-semibold text-fg">{titre}</h3>
          {sousTitre && (
            <p className="mt-0.5 truncate text-xs text-muted">{sousTitre}</p>
          )}
        </div>
        <Button
          color="light"
          size="xs"
          aria-label="Fermer"
          onClick={onFermer}
          // Une cible de doigt sur téléphone, la taille d'avant au bureau.
          className="h-9 w-9 shrink-0 rounded p-0 md:h-6 md:w-6"
        >
          <X className="h-3.5 w-3.5" />
        </Button>
      </div>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 py-3 [overflow-wrap:anywhere]">
        {children}
      </div>
    </div>
    </>
  );
  return etroit ? createPortal(panneau, document.body) : panneau;
}

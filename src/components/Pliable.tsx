import { useState, type ReactNode } from "react";
import { ChevronDown } from "lucide-react";

interface Props {
  titre: ReactNode;
  icone?: ReactNode;
  /** Badges collés au titre, au DÉBUT de l'en-tête. Hors du bouton de pliage :
   *  un bouton ne peut pas en contenir un autre, et un badge cliquable ne doit
   *  pas replier la section. */
  badges?: ReactNode;
  /** Filtres/sélecteurs, au MILIEU de l'en-tête (ne plient pas la section). */
  filtres?: ReactNode;
  /** Boutons d'action, à la FIN de l'en-tête (ne plient pas la section). */
  actions?: ReactNode;
  defautOuvert?: boolean;
  /** Pilotage de l'extérieur (un bouton ailleurs qui ouvre la section). Sans
   *  lui, la section garde son propre état. */
  ouvert?: boolean;
  onBasculer?: (ouvert: boolean) => void;
  children: ReactNode;
  className?: string;
}

/** Section repliable (en-tête cliquable + chevron, façon VS Code) pour les
 *  « grands divs ». Angles droits, cohérente avec les surfaces de l'app.
 *
 *  L'en-tête a trois zones : identité (chevron, icône, titre, badges) au
 *  début · filtres au milieu · actions à la fin. Quand la place manque (au
 *  téléphone), il passe à la ligne : le titre se lit en entier, et les
 *  contrôles descendent sous lui plutôt que de le tronquer. */
export function Pliable({
  titre,
  icone,
  badges,
  filtres,
  actions,
  defautOuvert = true,
  ouvert: ouvertPilote,
  onBasculer,
  children,
  className = "",
}: Props) {
  const [ouvertLocal, setOuvertLocal] = useState(defautOuvert);
  const ouvert = ouvertPilote ?? ouvertLocal;
  const basculer = () => {
    setOuvertLocal(!ouvert);
    onBasculer?.(!ouvert);
  };
  return (
    <div className={`border border-bord bg-surface2 shadow-sm ${className}`}>
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 px-4 py-2.5">
        <button
          type="button"
          onClick={basculer}
          className="flex min-w-0 shrink items-center gap-2 text-left"
        >
          <ChevronDown
            className={`h-4 w-4 shrink-0 text-muted transition ${ouvert ? "" : "-rotate-90"}`}
          />
          {icone}
          <span className="min-w-0 break-words text-sm font-semibold text-fg">
            {titre}
          </span>
        </button>
        {badges && (
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            {badges}
          </div>
        )}
        {/* Centré : les deux `ml-auto`/`mr-auto` poussent les filtres au
            milieu de l'espace restant, sans dépendre d'une largeur fixe. */}
        {filtres && (
          <div className="mx-auto flex min-w-0 flex-wrap items-center gap-2 max-md:mx-0 max-md:basis-full">
            {filtres}
          </div>
        )}
        {actions && (
          <div
            className={`flex shrink-0 flex-wrap items-center gap-2 max-md:ml-0 max-md:basis-full ${filtres ? "" : "ml-auto"}`}
          >
            {actions}
          </div>
        )}
      </div>
      {/* `min-h-0` : sans lui, un parent qui borne sa hauteur (`max-h-*`) ne
          pourrait pas faire rétrécir cette zone, et le contenu déborderait au
          lieu de défiler. */}
      {ouvert && (
        <div className="min-h-0 flex-1 overflow-hidden border-t border-bord p-4">
          {children}
        </div>
      )}
    </div>
  );
}

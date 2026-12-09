import type { ReactNode } from "react";
import { Card } from "./ui";
import { ChevronRight, type LucideIcon } from "lucide-react";

// Card CTA canonique d'un projet (réf. GRAVEL `gravel/card`) : icône (Lucide),
// nom, description, et — si actionnable — un bouton SANS FOND avec icône.
// C'est aussi la forme du cran « appel à l'action » de l'échelle de dégradation
// (intra-degradation) : elle dit qu'une chose existe et comment l'ouvrir.

interface CtaCardProps {
  icon: LucideIcon;
  label: string;
  description?: ReactNode;
  /** Couleur d'accent de l'icône (hex). Défaut emerald. */
  color?: string;
  badge?: string;
  onClick?: () => void;
  /** Libellé du bouton CTA (défaut « Ouvrir »). */
  ctaLabel?: string;
  /** Carte inactive (fonction à venir) : grisée, non cliquable. */
  disabled?: boolean;
}

const DEFAUT_COULEUR = "#10b981";

export function CtaCard({
  icon: Icon,
  label,
  description,
  color = DEFAUT_COULEUR,
  badge,
  onClick,
  ctaLabel = "Ouvrir",
  disabled = false,
}: CtaCardProps) {
  const actionnable = typeof onClick === "function" && !disabled;

  return (
    <Card
      classeContenu="flex h-full flex-col gap-3 p-4"
      className={`h-full ${
        actionnable ? "cursor-pointer transition hover:shadow-md" : ""
      } ${disabled ? "opacity-60" : ""}`}
      onClick={actionnable ? onClick : undefined}
      role={actionnable ? "button" : undefined}
      tabIndex={actionnable ? 0 : undefined}
      onKeyDown={
        actionnable
          ? (e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                onClick?.();
              }
            }
          : undefined
      }
    >
      <div className="flex items-start justify-between gap-2">
        <span
          className="flex h-9 w-9 items-center justify-center"
          style={{ color }}
        >
          <Icon className="h-5 w-5" />
        </span>
        {badge && (
          <span className="bg-fg/10 px-2 py-0.5 text-[10px] font-semibold tracking-wide text-muted uppercase">
            {badge}
          </span>
        )}
      </div>

      <div className="min-w-0 flex-1">
        <h4 className="truncate text-sm font-semibold text-fg">{label}</h4>
        {description && (
          <p className="mt-0.5 text-xs leading-relaxed text-muted">
            {description}
          </p>
        )}
      </div>

      {actionnable && (
        <div className="flex justify-end">
          <span className="inline-flex items-center gap-1 px-2 py-1 text-xs text-fg/80 transition hover:bg-fg/10">
            {ctaLabel}
            <ChevronRight className="h-3.5 w-3.5" />
          </span>
        </div>
      )}
    </Card>
  );
}

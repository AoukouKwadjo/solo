import type { ReactNode } from "react";
import { Card } from "./ui";

// Surface de carte standard de l'app. Les `!` d'origine servaient à battre les
// classes par défaut de Flowbite ; la Card du dépôt portant déjà les tokens du
// thème, ils n'ont plus d'objet. Padding et gap restent configurables.

interface SurfaceCardProps {
  children: ReactNode;
  className?: string;
  /** Classe(s) de padding du contenu (défaut `p-5`). */
  padding?: string;
  /** Classe(s) de gap entre enfants directs (défaut `gap-4`). */
  gap?: string;
  onClick?: () => void;
}

export function SurfaceCard({
  children,
  className = "",
  padding = "p-5",
  gap = "gap-4",
  onClick,
}: SurfaceCardProps) {
  return (
    <Card
      classeContenu={`flex h-full flex-col ${gap} ${padding}`}
      className={`h-full ${className}`}
      onClick={onClick}
    >
      {children}
    </Card>
  );
}

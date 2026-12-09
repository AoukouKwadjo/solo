import type { HTMLAttributes } from "react";
import { cn } from "../../lib/cn";

// Remplace le Card de flowbite-react. Le `theme={{ root: { children } }}` de
// flowbite servait à reprendre la main sur le padding interne ; ici la classe
// du contenu est un `className` ordinaire, donc l'échappatoire disparaît.

export interface CardProps extends HTMLAttributes<HTMLDivElement> {
  /** Classes du conteneur interne (gap et padding). */
  classeContenu?: string;
}

export function Card({
  className,
  classeContenu = "flex flex-col gap-4 p-5",
  children,
  ...reste
}: CardProps) {
  return (
    <div
      className={cn("border border-bord bg-surface2 shadow-sm", className)}
      {...reste}
    >
      <div className={classeContenu}>{children}</div>
    </div>
  );
}

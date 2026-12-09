import {
  Cloud,
  Database,
  Globe,
  HardDrive,
  Link2,
  Monitor,
  Server,
  ShieldCheck,
  Smartphone,
  TabletSmartphone,
  Terminal,
  type LucideIcon,
} from "lucide-react";

import type { Acces, GenreAcces } from "./acces";

/** Une icône générique par genre — aucun logo de marque : elle dit **par où**
 *  l'on entre, pas qui a fabriqué la porte. */
const ICONE: Record<GenreAcces, LucideIcon> = {
  web: Globe,
  android: Smartphone,
  ios: TabletSmartphone,
  bureau: Monitor,
  api: Server,
  bd: Database,
  admin: ShieldCheck,
  ssh: Terminal,
  stockage: HardDrive,
  autre: Link2,
};

/** Une couleur par genre, pour qu'une rangée d'accès se lise d'un coup d'œil. */
export const COULEUR: Record<GenreAcces, string> = {
  web: "#2563eb",
  android: "#16a34a",
  ios: "#64748b",
  bureau: "#7c3aed",
  api: "#0891b2",
  bd: "#d97706",
  admin: "#dc2626",
  ssh: "#334155",
  stockage: "#0d9488",
  autre: "#6b7280",
};

/** Un environnement qui n'est pas sur cette machine. */
export function enLigne(a: Acces): boolean {
  return !/^(local|dev|développement|developpement)$/i.test(a.environnement) && a.environnement !== "";
}

/** L'icône d'un genre écrit tel quel (la liste des projets n'a que le genre). */
export function IconeGenre({
  genre,
  className,
  style,
}: {
  genre: string;
  className?: string;
  style?: React.CSSProperties;
}) {
  const Icone = ICONE[genre as GenreAcces] ?? ICONE.autre;
  return <Icone className={className} style={style} />;
}

export function IconeAcces({ acces, className }: { acces: Acces; className?: string }) {
  // Une base en ligne n'est pas une base locale : le nuage le dit.
  const Icone = acces.genre === "bd" && enLigne(acces) ? Cloud : ICONE[acces.genre];
  return <Icone className={className} />;
}

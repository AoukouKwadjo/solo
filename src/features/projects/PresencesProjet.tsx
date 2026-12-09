import { GitBranch, MonitorSmartphone } from "lucide-react";

import { COULEUR, IconeGenre } from "../acces/IconeAcces";
import { GENRES, type GenreAcces } from "../acces/acces";
import type { ProjetAvecTags } from "../../types";

const LIBELLE: Record<GenreAcces, string> = {
  web: "un site",
  android: "une app Android",
  ios: "une app iOS",
  bureau: "une app de bureau",
  api: "une API",
  bd: "une base de données",
  admin: "une administration",
  ssh: "un serveur SSH",
  stockage: "un stockage",
  autre: "un autre accès",
};

/** Où le projet existe hors de sa machine, en icônes à côté de son nom : ses
 *  **accès** déclarés (`.solo/acces.md`), son **dépôt distant**, les
 *  **appareils** jumelés qui l'ont ouvert. Des icônes génériques — aucun logo
 *  de marque ; le détail est dans l'infobulle. Rien à montrer : rien n'est
 *  rendu. */
export function PresencesProjet({
  projet: p,
  className = "",
  sansCouleur = false,
}: {
  projet: ProjetAvecTags;
  className?: string;
  /** Sur un fond qui impose sa couleur (pastille d'état du bureau). */
  sansCouleur?: boolean;
}) {
  const acces = (p.acces ?? []).filter((g, i, t) => t.indexOf(g) === i);
  const appareils = p.appareils ?? [];
  if (acces.length === 0 && !p.depot && appareils.length === 0) return null;
  const connu = (g: string): GenreAcces =>
    (GENRES as readonly string[]).includes(g) ? (g as GenreAcces) : "autre";
  const icone = "h-3.5 w-3.5 shrink-0";
  return (
    <span className={`inline-flex shrink-0 items-center gap-1 ${className}`}>
      {acces.map((g) => (
        <span key={g} title={`Accès : ${LIBELLE[connu(g)]}`} aria-label={`Accès : ${LIBELLE[connu(g)]}`}>
          <IconeGenre
            genre={g}
            className={icone}
            {...(sansCouleur ? {} : { style: { color: COULEUR[connu(g)] } })}
          />
        </span>
      ))}
      {p.depot && (
        <span title={`Dépôt distant : ${p.depot}`} aria-label={`Dépôt distant : ${p.depot}`}>
          <GitBranch className={`${icone} ${sansCouleur ? "" : "text-orange-600 dark:text-orange-400"}`} />
        </span>
      )}
      {appareils.length > 0 && (
        <span
          title={`Ouvert sur : ${appareils.join(", ")}`}
          aria-label={`Ouvert sur : ${appareils.join(", ")}`}
        >
          <MonitorSmartphone className={`${icone} ${sansCouleur ? "" : "text-indigo-600 dark:text-indigo-400"}`} />
        </span>
      )}
    </span>
  );
}

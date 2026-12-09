import { useEffect, type ReactNode } from "react";
import { ArrowUpRight } from "lucide-react";

import { useRevision } from "../../stores/connaissance";
import { useIdeationStore } from "../../stores/ideation";
import { useMentionsStore } from "../../stores/mentions";
import { useRessourceStore } from "../../stores/ressource";
import type { CibleMention } from "../../types";
import { libelleDe, zoneDe } from "./mentions";
import { useNavigationProjet } from "./navigation";

/** Va vers une cible : se place d'abord dans la bonne idéation ou sur la bonne
 *  note, puis ouvre l'écran. */
export function allerVers(c: CibleMention, projetId: number, naviguer: (m: string, o: string) => void): boolean {
  const z = zoneDe(c);
  if (!z) return false;
  if (c.ideation) useIdeationStore.getState().choisirIdeation(projetId, c.ideation);
  // L'écran d'abord, la page ensuite : au téléphone, chacun est une entrée de
  // l'historique, et « retour » les défait dans l'ordre inverse.
  naviguer(z.module, z.onglet);
  if (c.genre === "note") useRessourceStore.getState().aller(projetId, "notes", { page: "voir", id: c.code });
  return true;
}

/** La liste des cibles du projet, tenue à jour avec la connaissance. */
export function useCibles(projetId: number | undefined): Map<string, CibleMention> | undefined {
  const revision = useRevision(projetId ?? -1);
  const assurer = useMentionsStore((s) => s.assurer);
  const entree = useMentionsStore((s) => (projetId === undefined ? undefined : s.parProjet[projetId]));
  useEffect(() => {
    if (projetId !== undefined) assurer(projetId, revision);
  }, [projetId, revision, assurer]);
  return entree?.cibles;
}

/** Une mention `[[code]]` rendue : un lien vers l'écran de l'élément, ou — code
 *  inconnu, ou hors d'un projet — le texte, souligné en pointillé pour dire
 *  qu'il voulait désigner quelque chose. */
export function Mention({ code, children }: { code: string; children?: ReactNode }) {
  const nav = useNavigationProjet();
  const cibles = useCibles(nav?.projetId);
  const c = cibles?.get(code);
  const libelleExplicite = typeof children === "string" && children !== code ? children : undefined;
  const texte = libelleDe(code, libelleExplicite, c);
  const zone = c ? zoneDe(c) : null;

  if (!nav || !c || !zone) {
    return (
      <span
        className="border-b border-dashed border-muted/60 text-fg"
        title={c ? `${code} — pas d'écran pour ce genre d'élément` : `${code} — inconnu dans ce projet`}
      >
        {texte}
      </span>
    );
  }
  return (
    <button
      type="button"
      onClick={(e) => {
        e.stopPropagation();
        allerVers(c, nav.projetId, nav.naviguer);
      }}
      title={`${c.titre ?? code} · ${code}`}
      className="inline-flex items-baseline gap-0.5 rounded bg-indigo-500/10 px-1 font-medium text-indigo-600 hover:bg-indigo-500/20 dark:text-indigo-300"
    >
      {texte}
      <ArrowUpRight className="h-3 w-3 self-center" />
    </button>
  );
}

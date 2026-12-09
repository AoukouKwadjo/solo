import { ArchiveRestore, Folder, FolderMinus, FolderPlus, Trash2, X } from "lucide-react";

import type { MenuItem } from "../../components/ContextMenu";
import { ContextMenu } from "../../components/ContextMenu";
import { useCorbeilleStore } from "../../stores/corbeille";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import type { ProjetAvecTags } from "../../types";
import { construireArbreDossiers, type NoeudDossier } from "./dossiers-ui";

interface Props {
  x: number;
  y: number;
  /** Projets actuellement sélectionnés (Ctrl+clic). */
  projets: ProjetAvecTags[];
  onFermer: () => void;
  onViderSelection: () => void;
}

/** Menu contextuel d'une **sélection multiple** de tuiles : ajoute/retire tout le
 *  lot dans un dossier (un même projet pouvant vivre dans plusieurs dossiers), ou
 *  met tout le lot à la corbeille. Les actions s'appliquent à chaque projet sélectionné. */
export function SelectionContextMenu({
  x,
  y,
  projets,
  onFermer,
  onViderSelection,
}: Props) {
  const dossiers = useProjetsStore((s) => s.dossiers);
  const ajouterAuDossier = useProjetsStore((s) => s.ajouterAuDossier);
  const retirerDuDossier = useProjetsStore((s) => s.retirerDuDossier);
  const modifier = useProjetsStore((s) => s.modifier);
  const notifier = useNotificationsStore((s) => s.notifier);
  const demanderSuppression = useCorbeilleStore((s) => s.demander);

  const n = projets.length;
  const lot = `${n} projet${n > 1 ? "s" : ""}`;

  const appliquer = async (
    action: (p: ProjetAvecTags) => Promise<void>,
    message: string,
  ) => {
    try {
      // Séquentiel : chaque mutation recharge le store ; évite les courses.
      for (const p of projets) await action(p);
      notifier(message, "succes");
    } catch (e) {
      notifier(String(e), "erreur");
    }
  };

  const ajouter = (dossierId: number, nom: string) => () =>
    void appliquer(
      (p) => ajouterAuDossier(p.id, dossierId),
      `${lot} ajouté${n > 1 ? "s" : ""} à « ${nom} ».`,
    );

  const retirer = (dossierId: number, nom: string) => () =>
    void appliquer(
      (p) => retirerDuDossier(p.id, dossierId),
      `${lot} retiré${n > 1 ? "s" : ""} de « ${nom} ».`,
    );

  // Dossiers où AU MOINS un projet sélectionné est rangé (cibles du « Retirer de… »).
  const dossiersDuLot = new Set(projets.flatMap((p) => p.dossier_ids));

  const sousMenuAjout = (noeuds: NoeudDossier[]): MenuItem[] =>
    noeuds.map((n) => {
      const icone = <Folder className="h-3.5 w-3.5 shrink-0 text-muted" />;
      if (n.enfants.length === 0) {
        return { label: n.nom, icone, onClick: ajouter(n.id, n.nom) };
      }
      return {
        label: n.nom,
        icone,
        enfants: [
          { label: "Ce dossier", onClick: ajouter(n.id, n.nom) },
          ...sousMenuAjout(n.enfants),
        ],
      };
    });

  const sousMenuRetrait = (noeuds: NoeudDossier[]): MenuItem[] =>
    noeuds
      .map((n): MenuItem | null => {
        const enfants = sousMenuRetrait(n.enfants);
        const ici = dossiersDuLot.has(n.id);
        if (!ici && enfants.length === 0) return null; // rien à retirer sous cette branche
        const icone = <Folder className="h-3.5 w-3.5 shrink-0 text-muted" />;
        if (enfants.length === 0) {
          return { label: n.nom, icone, onClick: retirer(n.id, n.nom) };
        }
        return {
          label: n.nom,
          icone,
          enfants: ici
            ? [{ label: "Ce dossier", onClick: retirer(n.id, n.nom) }, ...enfants]
            : enfants,
        };
      })
      .filter((m): m is MenuItem => m !== null);

  const arbre = construireArbreDossiers(dossiers);
  const itemsRetrait = sousMenuRetrait(arbre);

  // Une sélection dans la corbeille : rendre ou supprimer, rien d'autre.
  if (projets.length > 0 && projets.every((p) => p.etat === "archive")) {
    const corbeille: MenuItem[] = [
      { label: `${lot} dans la corbeille`, onClick: () => {} },
      {
        label: "Restaurer",
        separateurAvant: true,
        icone: <ArchiveRestore className="h-3.5 w-3.5 shrink-0 text-muted" />,
        onClick: () =>
          void appliquer(
            (p) => modifier(p.id, { etat: "actif" }),
            `${lot} restauré${n > 1 ? "s" : ""}.`,
          ).then(onViderSelection),
      },
      {
        label: "Supprimer définitivement…",
        danger: true,
        icone: <Trash2 className="h-3.5 w-3.5 shrink-0" />,
        onClick: () => {
          demanderSuppression(projets);
          onViderSelection();
        },
      },
    ];
    return <ContextMenu x={x} y={y} items={corbeille} onFermer={onFermer} />;
  }

  const items: MenuItem[] = [
    { label: `${lot} sélectionné${n > 1 ? "s" : ""}`, onClick: () => {} },
    {
      label: "Ajouter à un dossier…",
      separateurAvant: true,
      icone: <FolderPlus className="h-3.5 w-3.5 shrink-0 text-muted" />,
      enfants:
        arbre.length > 0
          ? sousMenuAjout(arbre)
          : [{ label: "Aucun dossier", onClick: () => {} }],
    },
    ...(itemsRetrait.length > 0
      ? [
          {
            label: "Retirer d'un dossier…",
            icone: <FolderMinus className="h-3.5 w-3.5 shrink-0 text-muted" />,
            enfants: itemsRetrait,
          },
        ]
      : []),
    {
      label: "Mettre à la corbeille",
      separateurAvant: true,
      danger: true,
      icone: <Trash2 className="h-3.5 w-3.5 shrink-0" />,
      onClick: () =>
        void appliquer(
          (p) => modifier(p.id, { etat: "archive" }),
          `${lot} mis à la corbeille.`,
        ).then(onViderSelection),
    },
    {
      label: "Vider la sélection",
      icone: <X className="h-3.5 w-3.5 shrink-0 text-muted" />,
      onClick: onViderSelection,
    },
  ];

  return <ContextMenu x={x} y={y} items={items} onFermer={onFermer} />;
}

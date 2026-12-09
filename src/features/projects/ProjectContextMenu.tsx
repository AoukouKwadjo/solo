import { ArchiveRestore, Check, CheckSquare, Eye, EyeOff, Folder, RefreshCcwDot, Trash2 } from "lucide-react";

import type { MenuItem } from "../../components/ContextMenu";
import { ContextMenu } from "../../components/ContextMenu";
import { runnerApi } from "../../lib/bridge-api";
import { useCorbeilleStore } from "../../stores/corbeille";
import { useGabaritsStore } from "../../stores/gabarits";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import { useWindowsStore } from "../../stores/windows";
import { OUVERTURE_PROJET } from "../modules/declaration";
import type { ProjetAvecTags } from "../../types";
import { construireArbreDossiers, type NoeudDossier } from "./dossiers-ui";
import { idMasque } from "./filtres-ui";
import { lancerProjet } from "./lancer";

interface Props {
  x: number;
  y: number;
  projet: ProjetAvecTags;
  onFermer: () => void;
  /** Ouvrir le projet autrement qu'en fenêtre (le client web navigue). */
  onVoir?: (projet: ProjetAvecTags) => void;
  /** Entrer en sélection multiple à partir de ce projet (liste du téléphone). */
  onSelectionner?: (projet: ProjetAvecTags) => void;
}

/** Menu contextuel (clic droit) d'un projet. « Voir » ouvre la page de
 *  description ; les actions du Command Runner sont des stubs notifiés. */
export function ProjectContextMenu({ x, y, projet, onFermer, onVoir, onSelectionner }: Props) {
  const ouvrir = useWindowsStore((s) => s.ouvrir);
  const charger = useProjetsStore((s) => s.charger);
  const modifier = useProjetsStore((s) => s.modifier);
  const dossiers = useProjetsStore((s) => s.dossiers);
  const ajouterAuDossier = useProjetsStore((s) => s.ajouterAuDossier);
  const retirerDuDossier = useProjetsStore((s) => s.retirerDuDossier);
  const notifier = useNotificationsStore((s) => s.notifier);
  const ouvrirGabarits = useGabaritsStore((s) => s.ouvrir);
  const demanderSuppression = useCorbeilleStore((s) => s.demander);

  // Un projet peut vivre dans plusieurs dossiers : « Ranger dans… » est un
  // basculement (présent → on retire, absent → on ajoute). Une coche marque les
  // dossiers où le projet est déjà rangé.
  const dossiersActuels = new Set(projet.dossier_ids);

  const basculer = (dossierId: number, nom: string) => () => {
    const dedans = dossiersActuels.has(dossierId);
    const op = dedans
      ? retirerDuDossier(projet.id, dossierId)
      : ajouterAuDossier(projet.id, dossierId);
    void op
      .then(() =>
        notifier(
          dedans
            ? `« ${projet.nom} » retiré de « ${nom} ».`
            : `« ${projet.nom} » ajouté à « ${nom} ».`,
          "succes",
        ),
      )
      .catch((e) => notifier(String(e), "erreur"));
  };

  // Sous-menu « Ranger dans… » qui épouse l'arbre des dossiers : un flyout par
  // niveau (jamais une longue liste plate). Un dossier à sous-dossiers propose
  // « Ce dossier » pour l'y basculer directement, puis ses enfants. La coche
  // indique l'appartenance courante.
  const coche = (dossierId: number) =>
    dossiersActuels.has(dossierId) ? (
      <Check className="h-3.5 w-3.5 shrink-0 text-emerald-500" />
    ) : (
      <Folder className="h-3.5 w-3.5 shrink-0 text-muted" />
    );

  const sousMenuDossiers = (noeuds: NoeudDossier[]): MenuItem[] =>
    noeuds.map((n) => {
      if (n.enfants.length === 0) {
        return { label: n.nom, icone: coche(n.id), onClick: basculer(n.id, n.nom) };
      }
      return {
        label: n.nom,
        icone: coche(n.id),
        enfants: [
          { label: "Ce dossier", onClick: basculer(n.id, n.nom) },
          ...sousMenuDossiers(n.enfants),
        ],
      };
    });

  const aVenir = (action: string) => () =>
    notifier(`${action} : fonctionnalité à venir…`);

  const ouvrirDossier = () => {
    runnerApi
      .ouvrirChemin(projet.chemin, { action: "Ouvrir le dossier", projetId: projet.id })
      .then(() => notifier(`Dossier de « ${projet.nom} » ouvert.`, "succes"))
      .catch((e) => notifier(String(e), "erreur"));
  };

  const voir: MenuItem = {
    label: "Voir",
    separateurAvant: true,
    onClick: () =>
      onVoir
        ? onVoir(projet)
        : ouvrir(projet.nom, { type: "module", projetId: projet.id, ...OUVERTURE_PROJET }),
  };

  // Tout est là, sur tous les clients : depuis un appareil, ce qui agit sur la
  // machine lui est proposé (Historique › File d'attente) et le clonage ou les
  // gabarits s'ouvrent en page.
  const gestes: MenuItem[] = [
    { label: "Lancer", onClick: () => void lancerProjet(projet, notifier) },
    { label: "Ouvrir le dossier", onClick: ouvrirDossier },
    { label: "Lancer en admin", onClick: aVenir("Lancer en admin") },
    {
      label: "Cloner",
      separateurAvant: true,
      onClick: () =>
        ouvrir(`Cloner ${projet.nom}`, { type: "clone", projetId: projet.id }),
    },
    { label: "Publier", onClick: aVenir("Publier") },
    {
      // Ouvre l'aperçu : rien n'est remplacé avant confirmation.
      label: "Mettre à jour les gabarits .claude…",
      icone: <RefreshCcwDot className="h-3.5 w-3.5 shrink-0 text-muted" />,
      onClick: () => ouvrirGabarits({ id: projet.id, nom: projet.nom }),
    },
  ];

  const masque = idMasque(dossiers);
  const estMasque = masque !== null && dossiersActuels.has(masque);

  // Dans la corbeille, il n'y a que deux issues : rendre ou supprimer.
  if (projet.etat === "archive") {
    const corbeille: MenuItem[] = [
      voir,
      ...(onSelectionner
        ? [{ label: "Sélectionner", icone: <CheckSquare className="h-3.5 w-3.5 shrink-0 text-muted" />, onClick: () => onSelectionner(projet) }]
        : []),
      {
        label: "Restaurer",
        separateurAvant: true,
        icone: <ArchiveRestore className="h-3.5 w-3.5 shrink-0 text-muted" />,
        onClick: () =>
          void modifier(projet.id, { etat: "actif" })
            .then(() => notifier(`« ${projet.nom} » restauré.`, "succes"))
            .catch((e) => notifier(String(e), "erreur")),
      },
      {
        label: "Supprimer définitivement…",
        danger: true,
        icone: <Trash2 className="h-3.5 w-3.5 shrink-0" />,
        onClick: () => demanderSuppression([projet]),
      },
    ];
    return <ContextMenu x={x} y={y} items={corbeille} onFermer={onFermer} />;
  }

  const items: MenuItem[] = [
    { label: "Rafraîchir", onClick: () => void charger() },
    voir,
    ...(onSelectionner
      ? [{ label: "Sélectionner", icone: <CheckSquare className="h-3.5 w-3.5 shrink-0 text-muted" />, onClick: () => onSelectionner(projet) }]
      : []),
    ...gestes,
    {
      label: "Ranger dans…",
      separateurAvant: true,
      icone: <Folder className="h-3.5 w-3.5 shrink-0 text-muted" />,
      enfants:
        dossiers.length > 0
          ? sousMenuDossiers(construireArbreDossiers(dossiers))
          : [{ label: "Aucun dossier", onClick: () => {} }],
    },
    ...(masque !== null
      ? [
          {
            // Masqué : on le garde sans le voir ; le retirer le rend à ses
            // dossiers.
            label: estMasque ? "Ne plus masquer" : "Masquer",
            icone: estMasque ? (
              <Eye className="h-3.5 w-3.5 shrink-0 text-muted" />
            ) : (
              <EyeOff className="h-3.5 w-3.5 shrink-0 text-muted" />
            ),
            onClick: basculer(masque, "Masqué"),
          },
        ]
      : []),
    {
      label: "Mettre à la corbeille",
      separateurAvant: true,
      danger: true,
      icone: <Trash2 className="h-3.5 w-3.5 shrink-0" />,
      onClick: () =>
        void modifier(projet.id, { etat: "archive" })
          .then(() => notifier(`« ${projet.nom} » mis à la corbeille.`, "succes"))
          .catch((e) => notifier(String(e), "erreur")),
    },
  ];

  return <ContextMenu x={x} y={y} items={items} onFermer={onFermer} />;
}

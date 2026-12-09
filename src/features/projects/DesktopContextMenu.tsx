import type { MenuItem } from "../../components/ContextMenu";
import { ContextMenu } from "../../components/ContextMenu";
import { surMachine } from "../../lib/mode-client";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import { useWindowsStore } from "../../stores/windows";
import { useAppareilsStore } from "../../stores/appareils";

interface Props {
  x: number;
  y: number;
  onFermer: () => void;
}

/** Menu contextuel du bureau (clic droit zone vide de la liste). */
export function DesktopContextMenu({ x, y, onFermer }: Props) {
  const ouvrir = useWindowsStore((s) => s.ouvrir);
  const charger = useProjetsStore((s) => s.charger);
  const creerDossier = useProjetsStore((s) => s.creerDossier);
  const notifier = useNotificationsStore((s) => s.notifier);
  const ouvrirAppareils = useAppareilsStore((s) => s.ouvrir);

  // Créer et scanner touchent le disque : depuis un appareil, l'assistant
  // s'ouvre quand même, et ce qu'il fait sur la machine lui est proposé. Seule
  // la gestion des appareils reste au bureau (`security.md` n° 4).
  const items: MenuItem[] = [
    { label: "Rafraîchir", onClick: () => void charger() },
    { label: "Nouveau projet", onClick: () => ouvrir("Nouveau projet", { type: "creation" }) },
    {
      // Crée un dossier racine à renommer ensuite dans la barre (menu ▾ du dossier).
      label: "Nouveau dossier",
      onClick: () =>
        void creerDossier("Nouveau dossier", null)
          .then(() =>
            notifier("Dossier créé — renomme-le par son menu (▾ au bureau, appui long au téléphone).", "succes"),
          )
          .catch((e) => notifier(String(e), "erreur")),
    },
    {
      label: "Scanner un répertoire…",
      separateurAvant: true,
      onClick: () => ouvrir("Scanner un répertoire", { type: "scan" }),
    },
    ...(surMachine() ? [{ label: "Mes appareils…", separateurAvant: true, onClick: ouvrirAppareils }] : []),
  ];

  return <ContextMenu x={x} y={y} items={items} onFermer={onFermer} />;
}

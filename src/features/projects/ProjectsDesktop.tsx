import { useEffect } from "react";
import { Smartphone } from "lucide-react";

import { ThemeToggle } from "../../components/ThemeToggle";
import { Toaster } from "../../components/Toaster";
import { useProjetsStore } from "../../stores/projects";
import { useAppareilsStore } from "../../stores/appareils";
import { ModaleAppareils } from "../appareils/ModaleAppareils";
import { ModaleMajGabarits } from "../project-detail/MajGabarits";
import { DialogueSuppression } from "./DialogueSuppression";
import { WindowsLayer } from "../windows/WindowsLayer";

/** Le fond d'écran de la liste des projets — partagé avec le client web en
 *  écran large (`src/mobile/ListeLarge`). */
export const FOND_BUREAU = "url('https://images.alphacoders.com/136/thumb-1920-1361680.png')";

/** La fenêtre principale de Solo : la liste des projets, seule, sur le fond
 *  d'écran. Plus de barre des tâches : un projet, la création ou le scan
 *  s'ouvrent chacun dans leur propre fenêtre système (`lib/fenetres-os.ts`). */
export function ProjectsDesktop() {
  // Les autres fenêtres ne partagent pas la mémoire de celle-ci : en revenant
  // sur la liste, on relit les projets, pour voir ce qui a été créé ou modifié
  // ailleurs.
  const charger = useProjetsStore((s) => s.charger);
  const ouvrirAppareils = useAppareilsStore((s) => s.ouvrir);
  useEffect(() => {
    const surFocus = () => void charger();
    window.addEventListener("focus", surFocus);
    return () => window.removeEventListener("focus", surFocus);
  }, [charger]);

  return (
    <div
      className="relative Z-100 flex h-screen w-full overflow-hidden bg-bg bg-cover bg-center text-fg"
      style={{ backgroundImage: FOND_BUREAU }}
    >
      <WindowsLayer />
      <div className="absolute right-4 bottom-4 z-40 flex items-center rounded-full bg-indigo-950/90 shadow-lg shadow-indigo-950/40">
        <button
          type="button"
          onClick={ouvrirAppareils}
          title="Mes appareils — consulter Solo depuis le téléphone"
          aria-label="Mes appareils"
          className="flex h-9 w-9 items-center justify-center text-indigo-100 transition hover:text-white"
        >
          <Smartphone className="h-4 w-4" />
        </button>
        <ThemeToggle enLigne />
      </div>
      <Toaster />
      {/* Ouverte depuis le menu contextuel d'un projet. */}
      <ModaleMajGabarits />
      <ModaleAppareils />
      <DialogueSuppression />
    </div>
  );
}

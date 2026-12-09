import { Smartphone } from "lucide-react";

import { FOND_BUREAU } from "../features/projects/ProjectsDesktop";
import { ProjectsView } from "../features/projects/ProjectsView";
import { BoutonTheme } from "./BoutonTheme";
import { adresseProjet, aller } from "./route";

/** La liste des projets du client web, sur un écran large : celle du bureau —
 *  fond d'écran, dossiers, recherche, grille de tuiles, menus contextuels —
 *  moins ce qui agit sur la machine (créer, scanner, lancer, ouvrir un
 *  dossier : `ProjectsView` et ses menus les retirent d'eux-mêmes). Ouvrir un
 *  projet navigue dans la page au lieu d'ouvrir une fenêtre. */
export function ListeLarge() {
  return (
    <div
      className="relative flex h-dvh w-full overflow-hidden bg-bg bg-cover bg-center text-fg"
      style={{ backgroundImage: FOND_BUREAU }}
    >
      <div className="min-w-0 flex-1">
        <ProjectsView onOuvrir={(p) => aller(adresseProjet(p.id))} />
      </div>
      <div className="absolute right-4 bottom-4 z-40 flex items-center gap-1 rounded-full bg-surface/90 p-1 shadow-lg backdrop-blur">
        <span
          className="flex h-10 w-10 items-center justify-center text-muted"
          title="Version web : consultation. Créer, lancer et synchroniser se font depuis Solo sur la machine."
        >
          <Smartphone className="h-5 w-5" />
        </span>
        <BoutonTheme />
      </div>
    </div>
  );
}

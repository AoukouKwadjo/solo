import { ChevronLeft } from "lucide-react";

import { CloneProjectForm } from "../features/projects/CloneProjectForm";
import { CreateProjectWizard } from "../features/projects/CreateProjectWizard";
import { ScanView } from "../features/projects/ScanView";
import type { ContenuFenetre, NavigateurPages } from "../stores/windows";
import { adresseFenetre, adresseProjet, aller, revenir } from "./route";

/** Où mène un contenu de fenêtre dans le client web : un projet ouvert devient
 *  sa page, ce que le bureau ouvre à part (création, scan, clone) une page
 *  « fenêtre ». */
function adresseDe(titre: string, contenu: ContenuFenetre): string {
  switch (contenu.type) {
    case "liste":
      return "#/";
    case "creation":
    case "scan":
    case "clone":
      return adresseFenetre(titre, contenu);
    case "module":
      return adresseProjet(contenu.projetId, contenu.module, contenu.onglet);
    case "fiche":
    case "parametres":
      return adresseProjet(contenu.projetId, "projet", contenu.type);
    case "git":
      return adresseProjet(contenu.projetId, "git");
    default:
      return adresseProjet(contenu.projetId);
  }
}

export const NAVIGATEUR_MOBILE: NavigateurPages = {
  ouvrir: (titre, contenu) => aller(adresseDe(titre, contenu)),
  fermer: revenir,
};

/** Une page « fenêtre » : la barre du haut, puis le même composant qu'au
 *  bureau. Ce qu'il fait sur la machine (créer le dossier, écrire le squelette,
 *  parcourir le disque) est **proposé** à la machine par la file d'attente. */
export function PageFenetre({ titre, contenu }: { titre: string; contenu: ContenuFenetre }) {
  return (
    <div className="flex h-dvh flex-col bg-surface">
      <header className="flex items-center gap-2 border-b border-bord px-3 py-2 pt-[max(0.5rem,env(safe-area-inset-top))]">
        <button
          type="button"
          onClick={revenir}
          className="flex items-center gap-0.5 rounded px-1 py-1 text-sm text-muted hover:bg-fg/10 hover:text-fg"
        >
          <ChevronLeft className="h-4 w-4" />
          Retour
        </button>
        <h1 className="min-w-0 flex-1 truncate text-base font-bold text-fg">{titre}</h1>
      </header>
      <p className="border-b border-bord bg-amber-500/10 px-4 py-2 text-xs text-fg">
        Ce qui touche à ta machine (dossiers, fichiers, commandes) lui est <strong>proposé</strong> : rien ne
        s'exécute avant que tu le confirmes devant elle, dans Historique › File d'attente.
      </p>
      <div className="min-h-0 flex-1 overflow-y-auto">{corps(contenu)}</div>
    </div>
  );
}

function corps(contenu: ContenuFenetre) {
  switch (contenu.type) {
    case "creation":
      return <CreateProjectWizard fenetreId="creation" tagInitial={contenu.tagInitial} />;
    case "scan":
      return <ScanView />;
    case "clone":
      return (
        <div className="mx-auto max-w-md p-4">
          <CloneProjectForm fenetreId={`projet-${contenu.projetId}`} projetId={contenu.projetId} />
        </div>
      );
    default:
      return <p className="p-4 text-sm text-muted">Cette page n'existe pas sur cet appareil.</p>;
  }
}

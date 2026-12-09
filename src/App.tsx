import { useEffect } from "react";

import { SelecteurChemin } from "./components/SelecteurChemin";
import { ProjectsDesktop } from "./features/projects/ProjectsDesktop";
import { FenetreSeule } from "./features/windows/FenetreSeule";
import { fenetreSeule } from "./lib/fenetres-os";
import { TooltipProvider } from "./components/ui";
import { useCapacitesStore } from "./stores/capacites";

function App() {
  // Ce dont l'agent est capable conditionne l'affichage de plusieurs actions :
  // on le demande une fois, au démarrage, avant que l'utilisateur ne clique.
  const charger = useCapacitesStore((s) => s.charger);
  useEffect(() => {
    void charger();
  }, [charger]);

  return (
    // Monté une seule fois pour toute l'app : 3 s d'immobilité sur un élément
    // actionnable avant que son infobulle (`Tooltip`/`TooltipRiche`) apparaisse.
    <TooltipProvider delayDuration={3000}>
      {/* La fenêtre principale montre la liste des projets ; toute autre
          fenêtre système montre le seul contenu que dit son adresse. */}
      {fenetreSeule() ? <FenetreSeule /> : <ProjectsDesktop />}
      {/* Monté une seule fois : sert toutes les demandes de choix de chemin
          quand le sélecteur natif n'existe pas (navigateur). */}
      <SelecteurChemin />
    </TooltipProvider>
  );
}

export default App;

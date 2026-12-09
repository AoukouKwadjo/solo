import { useEffect } from "react";

import { Toaster } from "../../components/Toaster";
import { ecouterNavigation, fenetreCourante } from "../../lib/fenetres-os";
import { useProjetsStore } from "../../stores/projects";
import { pageCourante, useWindowsStore } from "../../stores/windows";
import { ModaleMajGabarits } from "../project-detail/MajGabarits";
import { WindowsLayer } from "./WindowsLayer";

/** Une fenêtre système qui montre un seul contenu (un projet, la création, le
 *  scan), avec le design de toujours : la même barre de titre, les mêmes pages.
 *
 *  Elle est une page complète de l'interface, chargée pour elle seule : elle
 *  lit ses projets elle-même, et monte ses propres modales. */
export function FenetreSeule() {
  const ouvrir = useWindowsStore((s) => s.ouvrir);
  const fenetre = useWindowsStore((s) => s.fenetres[0]);
  const charger = useProjetsStore((s) => s.charger);

  // Le nom du projet, dans la barre de titre et dans Alt+Tab.
  useEffect(() => {
    void charger();
  }, [charger]);

  // Un autre clic sur ce projet, depuis la liste : on change de page ici.
  useEffect(() => ecouterNavigation((d) => ouvrir(d.titre, d.contenu)), [ouvrir]);

  const contenu = fenetre ? pageCourante(fenetre).contenu : null;
  const projetId = contenu && "projetId" in contenu ? contenu.projetId : null;
  const nomProjet = useProjetsStore((s) =>
    projetId === null ? null : (s.items.find((p) => p.id === projetId)?.nom ?? null),
  );
  const titre = nomProjet ?? (fenetre ? pageCourante(fenetre).titre : "");
  useEffect(() => {
    if (titre) fenetreCourante.titrer(`${titre} — Solo`);
  }, [titre]);

  return (
    <div className="relative h-screen w-full overflow-hidden bg-surface text-fg">
      <WindowsLayer />
      <Toaster />
      <ModaleMajGabarits />
    </div>
  );
}

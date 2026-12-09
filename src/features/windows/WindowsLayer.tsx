import type { CSSProperties } from "react";

import type { ContenuFenetre } from "../../stores/windows";
import { pageCourante, useWindowsStore } from "../../stores/windows";
import { ErrorBoundary } from "../../components/ErrorBoundary";
import { CloneProjectForm } from "../projects/CloneProjectForm";
import { ProjectFiche } from "../project-detail/ProjectFiche";
import { ProjectParametres } from "../project-detail/ProjectParametres";
import { CategorieConnaissance } from "../project-detail/CategorieConnaissance";
import { BdProjet } from "../project-detail/BdProjet";
import { CreateProjectWizard } from "../projects/CreateProjectWizard";
import { ProjectsView } from "../projects/ProjectsView";
import { ScanView } from "../projects/ScanView";
import { GitProjet } from "../git/GitProjet";
import { ActivitesProjet } from "../activites/ActivitesProjet";
import { AuditProjet } from "../audit/AuditProjet";
import { TestProjet } from "../test/TestProjet";
import { DecisionProjet } from "../decision/DecisionProjet";
import { EcranModule } from "../modules/EcranModule";
import { moduleDe, ongletDe } from "../modules/declaration";
import { EcranProjet } from "../presentation/EcranProjet";
import { FenetreInterne } from "./FenetreInterne";
import { FournisseurPageActive } from "./page-active";

/** Passe la navigation d'onglets au store : changer de module ou d'onglet est
 *  une **navigation** dans la fenêtre du projet, pas un remplacement. Le
 *  « Précédent » du store y ramène donc naturellement. */
function EcranModuleRoute({
  contenu,
}: {
  contenu: Extract<ContenuFenetre, { type: "module" }>;
}) {
  const ouvrir = useWindowsStore((s) => s.ouvrir);
  return (
    <EcranModule
      projetId={contenu.projetId}
      module={contenu.module}
      onglet={contenu.onglet}
      onNaviguer={(module, onglet) =>
        ouvrir(titreModule(module, onglet), {
          type: "module",
          projetId: contenu.projetId,
          module,
          onglet,
        })
      }
    />
  );
}

function titreModule(module: string, onglet: string): string {
  const m = moduleDe(module);
  return `${m.titre} · ${ongletDe(m, onglet).titre}`;
}

function contenuFenetre(id: string, contenu: ContenuFenetre) {
  switch (contenu.type) {
    case "liste":
      return <ProjectsView />;
    case "scan":
      return <ScanView />;
    case "creation":
      return <CreateProjectWizard fenetreId={id} tagInitial={contenu.tagInitial} />;
    case "module":
      return <EcranModuleRoute contenu={contenu} />;
    case "ecran":
      return <EcranProjet projetId={contenu.projetId} />;
    case "fiche":
      return <ProjectFiche projetId={contenu.projetId} />;
    case "parametres":
      return <ProjectParametres projetId={contenu.projetId} />;
    case "git":
      return <GitProjet projetId={contenu.projetId} />;
    case "activites":
      return <ActivitesProjet projetId={contenu.projetId} />;
    case "audit":
      return <AuditProjet projetId={contenu.projetId} />;
    case "test":
      return <TestProjet projetId={contenu.projetId} />;
    case "decision":
      return <DecisionProjet projetId={contenu.projetId} />;
    case "connaissance":
      return contenu.categorie === "db" ? (
        <BdProjet projetId={contenu.projetId} />
      ) : (
        <CategorieConnaissance
          projetId={contenu.projetId}
          categorie={contenu.categorie}
        />
      );
    case "clone":
      return (
        <div className="mx-auto max-w-md p-4">
          <CloneProjectForm fenetreId={id} projetId={contenu.projetId} />
        </div>
      );
  }
}

/** Identité d'une page dans sa fenêtre : deux passages sur le même onglet sont
 *  la même page (même règle que `memeContenu` du store). */
function clePage(c: ContenuFenetre): string {
  switch (c.type) {
    case "module":
      return `module:${c.module}:${c.onglet}`;
    case "connaissance":
      return `connaissance:${c.categorie}`;
    default:
      return c.type;
  }
}

/** Une page qu'on a quittée reste montée, seulement cachée : `content-visibility`
 *  saute son rendu sans détruire son état ni sa position de défilement. */
const CACHEE: CSSProperties = {
  visibility: "hidden",
  contentVisibility: "hidden",
  pointerEvents: "none",
};

/** Rend toutes les fenêtres, rabattues comprises, et dans chacune toutes les
 *  pages déjà visitées.
 *
 *  ## La mémoire entre les onglets
 *
 *  Changer d'onglet ou rabattre une fenêtre démontait la page : on perdait
 *  l'idéation choisie, les filtres, le panneau ouvert, le défilement, et il
 *  fallait tout reparcourir pour revenir où l'on était. Désormais une page
 *  visitée reste en vie, cachée ; y revenir la retrouve telle qu'on l'a
 *  laissée. Contrepartie assumée : ses données ne se rechargent pas d'elles-
 *  mêmes — c'est le rôle du bouton « Synchroniser ». */
export function WindowsLayer() {
  const fenetres = useWindowsStore((s) => s.fenetres);

  return (
    <>
      {fenetres.map((f) => {
        const courante = clePage(pageCourante(f).contenu);
        const pages = new Map<string, ContenuFenetre>();
        for (const p of f.pages) pages.set(clePage(p.contenu), p.contenu);
        return (
          <FenetreInterne key={f.id} fenetre={f}>
            {[...pages.entries()].map(([cle, contenu]) => {
              const active = cle === courante;
              return (
                <div
                  key={cle}
                  className={`absolute inset-0 pb-4 ${
                    contenu.type === "module" ? "overflow-hidden" : "overflow-auto"
                  }`}
                  style={active ? undefined : CACHEE}
                  aria-hidden={!active}
                  inert={!active}
                >
                  <FournisseurPageActive value={active && f.etat !== "rabattue"}>
                    <ErrorBoundary>{contenuFenetre(f.id, contenu)}</ErrorBoundary>
                  </FournisseurPageActive>
                </div>
              );
            })}
          </FenetreInterne>
        );
      })}
    </>
  );
}

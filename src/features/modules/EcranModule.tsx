import { GitProjet } from "../git/GitProjet";
import { IdeeProjet } from "../idee/IdeeProjet";
import { LancementProjet } from "../project-detail/LancementProjet";
import { ProjectFiche } from "../project-detail/ProjectFiche";
import { ProjectParametres } from "../project-detail/ProjectParametres";
import { LeftNav } from "./LeftNav";
import { RightNav } from "./RightNav";
import { MODULES, moduleDe, ongletDe, type ModuleGraphique } from "./declaration";
import { Bloc, Cible, Pile } from "./onglets/cadre";
import { MemoireProjet, QuestionsProjet } from "./onglets/Memoire";
import {
  PersonaCouverture,
  PersonaFiches,
} from "./onglets/Persona";
import { PersonaAnalyses } from "../personas/Analyses";
import { PageDiagrammes } from "../diagrammes/PageDiagrammes";
import { FileAttente } from "../historique/FileAttente";
import { IdentifiantsProjet } from "../acces/IdentifiantsProjet";
import { ContexteNavigation } from "../mentions/navigation";
import { RessourceNotes } from "../documents/RessourceNotes";
import {
  HistoriqueAnomalies,
  HistoriqueCommits,
  HistoriqueDecisions,
} from "./onglets/Historique";

// L'écran d'un projet ouvert : **navigation à droite + onglets**, et rien d'autre.
//
//   contexte → sidebar **à gauche**, repliée : ce que la page déclare montrer
//   module   → navigation **à droite**, et couleur de la zone principale
//   onglet   → badges dans la barre de titre (rendus par `FenetreInterne`)
//   contenu  → la zone principale, teintée par le module
//
// La fenêtre, elle, reste blanche : c'est la zone de contenu qui prend la
// couleur. Teinter le châssis faisait l'inverse et se voyait à peine.
//
// La structure des modules et de leurs onglets est déclarée en dur dans
// `declaration.ts`. Ce fichier ne fait que la **rendre** : il ne choisit ni les
// modules, ni les onglets, ni les couleurs.
//
// ## Le seul aiguillage du fichier
//
// `contenu()` : un `switch` sur `(module, onglet)`. C'est bien une décision, et
// elle est assumée — ces onglets sont déclarés à la main, pas résolus par la
// couche de présentation. Le jour où celle-ci reprendra la main, ce `switch`
// disparaîtra au profit du registre `nom → composant`, qui existe déjà.

interface Props {
  projetId: number;
  module: string;
  onglet: string;
  onNaviguer: (module: string, onglet: string) => void;
  /** Les modules de la navigation de droite (tous, par défaut). */
  modules?: ModuleGraphique[];
}

export function EcranModule({ projetId, module, onglet, onNaviguer, modules = MODULES }: Props) {
  const m = moduleDe(module);
  const o = ongletDe(m, onglet);

  return (
    <div className="flex h-full min-h-0">
      <LeftNav projetId={projetId} module={m} onglet={o} />

      {/* La zone principale prend la couleur du module. Le contenu pose sa
          propre surface opaque par-dessus : une teinte pleine sous un tableau
          de commits le rendrait illisible. */}
      <div
        className="min-w-0 flex-1 overflow-y-auto"
        style={{ background: m.couleur }}
      >
        {contenuOnglet(m.code, o.code, projetId, onNaviguer)}
      </div>

      <RightNav
        modules={modules}
        actif={m.code}
        onChoisir={(code) => onNaviguer(code, moduleDe(code).onglets[0].code)}
      />
    </div>
  );
}

/** Le contenu d'un onglet — partagé avec le client mobile (`src/mobile/`), qui
 *  rend les mêmes pages dans une autre coquille. */
export function contenuOnglet(
  module: string,
  onglet: string,
  projetId: number,
  onNaviguer: (module: string, onglet: string) => void,
) {
  // Une mention `[[code]]`, où qu'elle soit rendue dans la page, sait vers
  // quel projet et par quel geste aller (`features/mentions/`).
  return (
    <ContexteNavigation.Provider value={{ projetId, naviguer: onNaviguer }}>
      {pageOnglet(module, onglet, projetId, onNaviguer)}
    </ContexteNavigation.Provider>
  );
}

function pageOnglet(
  module: string,
  onglet: string,
  projetId: number,
  onNaviguer: (module: string, onglet: string) => void,
) {
  switch (`${module}/${onglet}`) {
    /* ── Projet ───────────────────────────────────────────────────────── */
    case "projet/fiche":
      return <ProjectFiche projetId={projetId} onNaviguer={onNaviguer} />;
    case "projet/lancement":
      return <LancementProjet projetId={projetId} onNaviguer={onNaviguer} />;
    case "projet/identifiants":
      return <IdentifiantsProjet projetId={projetId} />;
    /* ── Documents ────────────────────────────────────────────────────── */
    case "documents/notes":
      // Une ressource : liste, voir, créer, modifier — des pages, pas des onglets.
      return <RessourceNotes projetId={projetId} />;

    case "projet/memoire":
      return <MemoireProjet projetId={projetId} />;
    case "projet/questions":
      return <QuestionsProjet projetId={projetId} />;
    case "projet/parametres":
      return <ProjectParametres projetId={projetId} />;

    /* ── Git ──────────────────────────────────────────────────────────── */
    case "git/etat":
      return (
        <Pile>
          <Bloc>
            <Cible
              nom="carte-stat-depot"
              projetId={projetId}
              sujet="depot-etat"
              libelle="État du dépôt"
            />
          </Bloc>
          <Bloc>
            <Cible
              nom="tableau-activite"
              projetId={projetId}
              sujet="activite-recente"
              libelle="Derniers commits"
            />
          </Bloc>
        </Pile>
      );
    case "git/branches":
      return (
        <Pile>
          <Bloc>
            <Cible
              nom="tableau-branches"
              projetId={projetId}
              sujet="depot-branches"
              libelle="Branches locales"
            />
          </Bloc>
        </Pile>
      );
    case "git/outils":
      return <GitProjet projetId={projetId} />;

    /* ── Persona ──────────────────────────────────────────────────────── */
    case "persona/personas":
      return <PersonaFiches projetId={projetId} />;
    case "persona/couverture":
      return <PersonaCouverture projetId={projetId} />;
    case "persona/analyses":
      return <PersonaAnalyses projetId={projetId} />;

    /* ── Diagrammes ───────────────────────────────────────────────────── */
    case "diagrammes/cas-utilisation":
      return <PageDiagrammes projetId={projetId} type="cas-utilisation" />;
    case "diagrammes/mct":
      return <PageDiagrammes projetId={projetId} type="mct" />;
    case "diagrammes/sequence":
      return <PageDiagrammes projetId={projetId} type="sequence" />;
    case "diagrammes/mcd":
      return <PageDiagrammes projetId={projetId} type="mcd" />;

    /* ── Historique ───────────────────────────────────────────────────── */
    case "historique/file":
      return <FileAttente projetId={projetId} />;
    case "historique/commits":
      return <HistoriqueCommits projetId={projetId} />;
    case "historique/decisions":
      return <HistoriqueDecisions projetId={projetId} />;
    case "historique/anomalies":
      return <HistoriqueAnomalies projetId={projetId} />;

    /* ── Idéation : les étapes de la chaîne, rendues par la page existante ── */
    default: {
      const etape = etapeDe(module, onglet);
      if (etape) return <IdeeProjet projetId={projetId} etape={etape} />;
      return (
        <Pile>
          <Bloc>
            <p className="text-sm text-muted">
              Onglet « {module}/{onglet} » sans contenu déclaré.
            </p>
          </Bloc>
        </Pile>
      );
    }
  }
}

/** L'étape d'idéation d'un onglet, s'il en porte une. */
function etapeDe(module: string, onglet: string) {
  if (module !== "ideation") return null;
  return moduleDe(module).onglets.find((o) => o.code === onglet)?.etape ?? null;
}

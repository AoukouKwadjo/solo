import { useEffect, useMemo, useState } from "react";
import { Code2, FolderOpen, Play, SquareTerminal } from "lucide-react";

import { Button } from "../../components/ui";
import { SurfaceCard } from "../../components/SurfaceCard";
import { connaissanceApi, runnerApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import { lancerProjet } from "../projects/lancer";
import { Pliable } from "../../components/Pliable";
import { usePanneauTerminal, useTerminalStore } from "../../stores/terminal";
import { ScaffoldProjet } from "./ScaffoldProjet";
import { BoutonExecution, TerminalExecution } from "./TerminalExecution";
import { ScriptsProjet, noeudsScaffold, noeudsScripts } from "./ScriptsProjet";
import { useRevision } from "../../stores/connaissance";
import { BoutonSynchroniser } from "./Synchroniser";
import { BandeAcces } from "../acces/BandeAcces";
import { lireAcces } from "../acces/acces";

/** Onglet « Lancement » du module Projet : tout ce qui démarre le projet, au
 *  même endroit.
 *
 *  - **Lancer** : les commandes `auto` de `script/lancement.md`, d'un geste —
 *    la même action que « Lancer » du menu de la tuile (`lancerProjet`), pas
 *    une seconde règle ;
 *  - les **séquences** déclarées dans `.solo/script/`, commande par commande,
 *    avec leur pré-vérification de ressources (`ScriptsProjet`, comme la Fiche) ;
 *  - le **scaffold** (`script/scaffold.md`) : ce que la création d'un projet de
 *    ce type met en place, où et pourquoi (`ScaffoldProjet`) ;
 *  - sous la bannière, les **accès** (`.solo/acces.md`) : toutes les portes
 *    vers l'application ou ses données, identifiants floutés (`BandeAcces`). */
export function LancementProjet({
  projetId,
  onNaviguer,
}: {
  projetId: number;
  onNaviguer?: (module: string, onglet: string) => void;
}) {
  const projet = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  const notifier = useNotificationsStore((s) => s.notifier);
  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [enCours, setEnCours] = useState(false);
  const panneau = usePanneauTerminal(projetId);
  const basculerPanneau = useTerminalStore((s) => s.basculer);

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  const arbre = useMemo(() => construireArbre(elements), [elements]);
  const scripts = useMemo(() => noeudsScripts(arbre), [arbre]);
  const scaffold = useMemo(() => noeudsScaffold(arbre), [arbre]);
  const acces = useMemo(() => lireAcces(arbre), [arbre]);

  if (!projet) {
    return <p className="p-6 text-sm text-muted">Ce projet n'existe plus.</p>;
  }

  const lancer = () => {
    setEnCours(true);
    void lancerProjet(projet, notifier).finally(() => setEnCours(false));
  };
  const ouvrirDossier = () =>
    runnerApi
      .ouvrirChemin(projet.chemin, { action: "Ouvrir le dossier", projetId: projet.id })
      .catch((e) => notifier(String(e), "erreur"));
  // Une console vide, placée dans le dossier : `ouvrir_terminal` attend une
  // commande, et `cd` est la seule qui ne fasse rien d'autre que s'y trouver.
  const ouvrirTerminal = () =>
    runnerApi
      .ouvrirTerminal("cd", projet.chemin, { action: "Ouvrir un terminal", projetId: projet.id })
      .catch((e) => notifier(String(e), "erreur"));

  // `code` est un `.cmd` sous Windows : il passe par le shell (`lancer_commande`),
  // qu'un lancement direct de programme ne trouverait pas.
  const ouvrirVsCode = () =>
    runnerApi
      .lancerCommande(`code "${projet.chemin}"`, projet.chemin, {
        action: "Ouvrir dans VS Code",
        projetId: projet.id,
      })
      .then(() => notifier(`« ${projet.nom} » ouvert dans VS Code.`, "succes"))
      .catch((e) => notifier(String(e), "erreur"));

  return (
    <div className="h-full space-y-4 overflow-y-auto bg-surface p-6">
      {/* `SurfaceCard` porte `h-full` : posée directement ici, chaque carte
          prenait toute la hauteur de l'onglet et repoussait les scripts hors
          de vue. Un parent sans hauteur ramène `h-full` à celle du contenu. */}
      <div>
      <SurfaceCard>
        <div className="flex flex-wrap items-center gap-3">
          <div className="min-w-0 flex-1 max-md:basis-full">
            <p className="text-sm font-semibold text-fg">Lancer {projet.nom}</p>
            <p className="text-xs text-muted">
              Exécute les commandes <code>auto</code> de{" "}
              <code>.solo/script/lancement.md</code> — à défaut, ouvre le dossier.
            </p>
          </div>
          <Button color="indigo" size="sm" onClick={lancer} disabled={enCours}>
            <Play className="mr-1.5 h-4 w-4" />
            {enCours ? "Lancement…" : "Lancer"}
          </Button>
          <BoutonExecution projetId={projetId} taille="sm" />
          <Button color="light" size="sm" onClick={ouvrirVsCode}>
            <Code2 className="mr-1.5 h-4 w-4" />
            VS Code
          </Button>
          <Button color="light" size="sm" onClick={ouvrirTerminal}>
            <SquareTerminal className="mr-1.5 h-4 w-4" />
            Terminal
          </Button>
          <Button color="light" size="sm" onClick={ouvrirDossier}>
            <FolderOpen className="mr-1.5 h-4 w-4" />
            Dossier
          </Button>
          <BoutonSynchroniser
            projetId={projetId}
            portee={["script", "acces"]}
            titre="Relit .solo/script/ et .solo/acces.md : le lancement, les séquences, le scaffold et les accès"
          />
        </div>
      </SurfaceCard>
      </div>

      <BandeAcces projetId={projetId} acces={acces} onNaviguer={onNaviguer} />

      {/* Sous l'en-tête : le terminal des exécutions en cours, un onglet par
          session. Ouvert par n'importe quel bouton « Exécution » de l'onglet. */}
      <Pliable
        icone={<SquareTerminal className="h-4 w-4 text-muted" />}
        titre="Exécution"
        ouvert={panneau.ouvert}
        onBasculer={() => basculerPanneau(projetId)}
      >
        <TerminalExecution projetId={projetId} chemin={projet.chemin} />
      </Pliable>

      <div>
        <ScriptsProjet projet={projet} scripts={scripts} />
      </div>

      <div>
        <ScaffoldProjet projet={projet} scaffold={scaffold} />
      </div>
    </div>
  );
}

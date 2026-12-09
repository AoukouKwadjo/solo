import { useEffect, useMemo, useState } from "react";

import { useProjetsStore } from "../../stores/projects";
import { useWindowsStore } from "../../stores/windows";
import { OUVERTURE_PROJET } from "../modules/declaration";
import type { ProjetAvecTags } from "../../types";
import { DesktopContextMenu } from "./DesktopContextMenu";
import { FilterBar } from "./FilterBar";
import { FolderBar } from "./FolderBar";
import { ProjectContextMenu } from "./ProjectContextMenu";
import { ProjectTile } from "./ProjectTile";
import { SelectionContextMenu } from "./SelectionContextMenu";
import { FilterModal } from "./FilterModal";
import {
  CORBEILLE,
  filtresVides,
  nbFiltresStructures,
  passeFiltres,
  type Filtres,
} from "./filtres-ui";
import { TuileErreur } from "../../components/TuileErreur";

interface MenuCtx {
  x: number;
  y: number;
  projet: ProjetAvecTags;
}

/** Contenu de la fenêtre « Projets » : barre de dossiers + champ de recherche
 *  (nom / état / type / tag), puis grille d'icônes. Ctrl/⌘ + clic sélectionne
 *  plusieurs tuiles ; un clic droit sur la sélection ouvre un menu qui agit sur
 *  tout le lot (un projet peut vivre dans plusieurs dossiers à la fois).
 *
 *  Le client web en écran large (`src/mobile/ListeLarge`) la reprend telle
 *  quelle : il passe `onOuvrir` (il navigue, il n'ouvre pas de fenêtre), et la
 *  tuile « Nouveau » — créer un projet écrit sur le disque — n'y paraît pas. */
export function ProjectsView({
  onOuvrir,
}: {
  onOuvrir?: (projet: ProjetAvecTags) => void;
} = {}) {
  const items = useProjetsStore((s) => s.items);
  const dossiers = useProjetsStore((s) => s.dossiers);
  const erreur = useProjetsStore((s) => s.erreur);
  const charger = useProjetsStore((s) => s.charger);
  const ouvrirFenetre = useWindowsStore((s) => s.ouvrir);
  const ouvrirProjet =
    onOuvrir ??
    ((proj: ProjetAvecTags) =>
      ouvrirFenetre(proj.nom, { type: "module", projetId: proj.id, ...OUVERTURE_PROJET }));

  // `null` = « Tout » ; sinon l'id du dossier filtré (barre de dossiers).
  const [dossierActif, setDossierActif] = useState<number | null>(null);
  const [filtres, setFiltres] = useState<Filtres>(filtresVides);
  const [modalFiltres, setModalFiltres] = useState(false);
  const [menu, setMenu] = useState<MenuCtx | null>(null);
  const [menuBureau, setMenuBureau] = useState<{ x: number; y: number } | null>(
    null,
  );
  const [menuSelection, setMenuSelection] = useState<{
    x: number;
    y: number;
  } | null>(null);

  // Sélection multiple (Ctrl/⌘ + clic) : ids des projets sélectionnés.
  const [selection, setSelection] = useState<Set<number>>(new Set());

  useEffect(() => {
    void charger();
  }, [charger]);

  // Le dossier filtré peut disparaître (suppression) → repli sur « Tout ».
  useEffect(() => {
    if (
      dossierActif != null &&
      dossierActif !== CORBEILLE &&
      !dossiers.some((d) => d.id === dossierActif)
    ) {
      setDossierActif(null);
    }
  }, [dossiers, dossierActif]);

  const visibles = useMemo(() => {
    // La corbeille et « Masqué » ne se voient qu'en les ouvrant : la règle
    // est dans `passeFiltres`, partagée avec le téléphone.
    return items
      .filter((p) => passeFiltres(p, filtres, dossierActif, dossiers))
      // Le dernier modifié d'abord : on ouvre la liste pour reprendre.
      .sort((a, b) => (b.modifie_le ?? "").localeCompare(a.modifie_le ?? ""));
  }, [items, dossiers, filtres, dossierActif]);

  // Purge de la sélection des projets devenus invisibles (filtre, archivage…).
  useEffect(() => {
    setSelection((sel) => {
      const visiblesIds = new Set(visibles.map((p) => p.id));
      const filtree = new Set([...sel].filter((id) => visiblesIds.has(id)));
      return filtree.size === sel.size ? sel : filtree;
    });
  }, [visibles]);

  const basculerSelection = (projet: ProjetAvecTags) =>
    setSelection((sel) => {
      const copie = new Set(sel);
      if (copie.has(projet.id)) copie.delete(projet.id);
      else copie.add(projet.id);
      return copie;
    });

  const viderSelection = () => setSelection(new Set());

  const projetsSelectionnes = visibles.filter((p) => selection.has(p.id));

  // Échap vide la sélection multiple (quand aucun menu contextuel n'est ouvert).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setSelection(new Set());
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div
      className="relative flex h-full flex-col bg-black/10 backdrop-blur-lg"
      onContextMenu={(e) => {
        e.preventDefault();
        setMenuBureau({ x: e.clientX, y: e.clientY });
      }}
      // Clic dans le vide (hors tuile) → on vide la sélection.
      onClick={viderSelection}
    >
      {erreur && (
        <TuileErreur erreur={erreur} className="mx-6 mt-4" />
      )}

      {/* Ligne des dossiers (centrée) avec la recherche + le bouton filtres épinglés
          à droite (position absolue → n'excentre pas les dossiers). */}
      <div className="relative">
        <FolderBar actif={dossierActif} onChanger={setDossierActif} />
        <div
          className="absolute top-1/2 right-6 -translate-y-1/2"
          onClick={(e) => e.stopPropagation()}
        >
          <FilterBar
            recherche={filtres.recherche}
            onRechercheChange={(v) =>
              setFiltres((f) => ({ ...f, recherche: v }))
            }
            nbFiltres={nbFiltresStructures(filtres)}
            onOuvrirFiltres={() => setModalFiltres(true)}
          />
        </div>
      </div>

      <div className="flex-1 flex justify-center items-center overflow-hidden px-8 py-2">
        <div className="grid h-full xl:max-h-2/3 w-full xl:max-w-7xl overflow-y-auto xl:overflow-x-auto overflow-x-hidden xl:overflow-y-hidden grid-flow-row xl:grid-flow-col grid-cols-3 sm:grid-cols-4 md:grid-cols-5 lg:grid-cols-6 xl:grid-cols-none xl:grid-rows-3 auto-rows-max xl:auto-cols-ma content-start gap-10">
          {visibles.map((p) => (
            <ProjectTile
              key={p.id}
              projet={p}
              selectionne={selection.has(p.id)}
              onSelect={basculerSelection}
              onOuvrir={ouvrirProjet}
              onMenu={(proj, e) => {
                // Clic droit sur une tuile sélectionnée (et sélection multiple) →
                // menu de lot ; sinon menu du projet seul.
                if (selection.has(proj.id) && selection.size > 1) {
                  setMenuSelection({ x: e.clientX, y: e.clientY });
                } else {
                  setMenu({ x: e.clientX, y: e.clientY, projet: proj });
                }
              }}
            />
          ))}

          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              ouvrirFenetre("Nouveau projet", { type: "creation" });
            }}
            title="Créer un projet"
            className="flex w-32 flex-col items-center justify-center gap-2 rounded-xl p-2 text-center text-muted transition hover:bg-fg/10 hover:text-fg"
          >
            <div className="flex h-24 w-24 items-center justify-center rounded-2xl border-2 border-dashed border-bord text-4xl backdrop-blur-sm">
              +
            </div>
            <span className="rounded-full px-2 py-0.5 text-[14px]">Nouveau</span>
          </button>
        </div>
      </div>

      {selection.size > 0 && (
        <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2">
          <span className="pointer-events-auto rounded-full bg-fg px-3 py-1 text-xs font-semibold text-bg shadow-lg">
            {selection.size} sélectionné{selection.size > 1 ? "s" : ""} — clic
            droit pour agir · Échap pour vider
          </span>
        </div>
      )}

      {modalFiltres && (
        <FilterModal
          filtres={filtres}
          onChanger={setFiltres}
          onFermer={() => setModalFiltres(false)}
        />
      )}

      {menu && (
        <ProjectContextMenu
          x={menu.x}
          y={menu.y}
          projet={menu.projet}
          onFermer={() => setMenu(null)}
          onVoir={onOuvrir}
        />
      )}
      {menuSelection && (
        <SelectionContextMenu
          x={menuSelection.x}
          y={menuSelection.y}
          projets={projetsSelectionnes}
          onFermer={() => setMenuSelection(null)}
          onViderSelection={() => {
            viderSelection();
            setMenuSelection(null);
          }}
        />
      )}
      {menuBureau && (
        <DesktopContextMenu
          x={menuBureau.x}
          y={menuBureau.y}
          onFermer={() => setMenuBureau(null)}
        />
      )}
    </div>
  );
}

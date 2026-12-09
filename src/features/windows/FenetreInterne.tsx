import type { MouseEvent as ReactMouseEvent, ReactNode } from "react";

import { ID_FENETRE_COURANTE, pageCourante, useWindowsStore } from "../../stores/windows";
import type { FenetreInterne as Fenetre } from "../../stores/windows";
import { TAILLE_MIN } from "../../stores/windows";
import { moduleDe, ongletDe } from "../modules/declaration";
import { OngletsBarre } from "../modules/OngletsBarre";
import { useProjetsStore } from "../../stores/projects";

interface Props {
  fenetre: Fenetre;
  children: ReactNode;
}

/** Fenêtre enfant : barre de titre (déplacement), rabattre / agrandir /
 *  fermer, redimensionnable (poignées E / S / SE). Plein écran quand
 *  `etat === "agrandie"`.
 *
 *  ## Ce que la barre de titre contient, et ne contient plus
 *
 *  À gauche, les **onglets du module actif** ; au centre, **« projet ›
 *  onglet »** ; les trois pastilles de fenêtre **à droite**. Plus de navigation ◀ ▶ : les
 *  flèches faisaient un troisième endroit où naviguer. Le titre, lui, est
 *  revenu — les onglets disent où l'on est dans un projet, pas dans lequel.
 *
 *  ## Le fond n'est jamais transparent
 *
 *  Plus de `bg-surface/80 backdrop-blur-md`. Un fond translucide laisse
 *  remonter le bureau sous un tableau de commits, et rend la lecture dépendante
 *  du fond d'écran. La fenêtre reste **blanche** ; c'est la zone principale qui
 *  prend la couleur du module. */
export function FenetreInterne({ fenetre, children }: Props) {
  const { id, etat, fermable, x, y, z, largeur, hauteur } = fenetre;
  const focus = useWindowsStore((s) => s.focus);
  const rabattre = useWindowsStore((s) => s.rabattre);
  const agrandir = useWindowsStore((s) => s.agrandir);
  const fermer = useWindowsStore((s) => s.fermer);
  const deplacer = useWindowsStore((s) => s.deplacer);
  const redimensionner = useWindowsStore((s) => s.redimensionner);
  const ouvrir = useWindowsStore((s) => s.ouvrir);

  const page = pageCourante(fenetre);
  const agrandie = etat === "agrandie";
  // La liste (fenêtre de base) n'a pas de barre de titre et se fond dans le bureau.
  const estListe = page.contenu.type === "liste";
  // La fenêtre que cette page incarne remplit la fenêtre système, qui porte
  // déjà le cadre, l'ombre et le redimensionnement : la barre de titre ne sert
  // plus qu'à la déplacer (`data-tauri-drag-region`, double-clic = agrandir).
  const systeme = id === ID_FENETRE_COURANTE;
  const contenu = page.contenu;

  // Les onglets du module actif, rendus dans la barre de titre. Hors fenêtre
  // de projet, il n'y en a pas : la barre ne porte alors que ses boutons.
  const mod = contenu.type === "module" ? moduleDe(contenu.module) : null;
  const ongletActif = mod && contenu.type === "module" ? ongletDe(mod, contenu.onglet) : null;

  // Le titre : « projet › onglet » pour une fenêtre de projet, sinon le titre de
  // la page. Lu depuis le store et non depuis `page.titre` : celui-ci devient
  // « Git · État » dès qu'on change d'onglet, et le nom du projet s'y perd.
  const projetId = "projetId" in contenu ? contenu.projetId : null;
  const nomProjet = useProjetsStore((s) =>
    projetId === null ? null : (s.items.find((p) => p.id === projetId)?.nom ?? null),
  );

  const demarrerDrag = (e: ReactMouseEvent) => {
    if (agrandie || systeme) return; // pas de drag en plein écran
    focus(id);
    const depX = e.clientX;
    const depY = e.clientY;
    const origX = x;
    const origY = y;
    const onMove = (ev: globalThis.MouseEvent) =>
      deplacer(id, origX + ev.clientX - depX, origY + ev.clientY - depY);
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const demarrerResize =
    (axe: "e" | "s" | "se") => (e: ReactMouseEvent) => {
      e.stopPropagation();
      focus(id);
      const depX = e.clientX;
      const depY = e.clientY;
      const origL = largeur;
      const origH = hauteur;
      const onMove = (ev: globalThis.MouseEvent) => {
        const l = axe === "s" ? origL : origL + ev.clientX - depX;
        const h = axe === "e" ? origH : origH + ev.clientY - depY;
        redimensionner(id, l, h);
      };
      const onUp = () => {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", onUp);
      };
      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", onUp);
    };

  // Rabattue : la fenêtre reste montée (sa mémoire avec), seulement cachée.
  const rabattue = etat === "rabattue" && !systeme;
  const plein = systeme || agrandie || (rabattue && fenetre.precedent === "agrandie");
  const cachee = rabattue
    ? ({ visibility: "hidden", contentVisibility: "hidden", pointerEvents: "none" } as const)
    : {};

  return (
    <div
      // La liste n'a pas de fond : son flou (`ProjectsView`) laisse voir le bureau.
      className={`arrondi absolute flex flex-col overflow-hidden ${
        estListe || systeme ? "" : "rounded-2xl border border-bord bg-surface shadow-2xl"
      } ${plein ? "inset-0" : ""}`}
      style={
        plein
          ? { zIndex: z, ...cachee }
          : {
              left: x,
              top: y,
              zIndex: z,
              width: largeur,
              height: hauteur,
              minWidth: TAILLE_MIN.largeur,
              minHeight: TAILLE_MIN.hauteur,
              ...cachee,
            }
      }
      aria-hidden={rabattue}
      inert={rabattue}
      onMouseDown={() => focus(id)}
    >
      {!estListe && (
        <div
          onMouseDown={demarrerDrag}
          data-tauri-drag-region={systeme || undefined}
          // Trois colonnes : onglets · fil d'Ariane · pastilles. Les deux bords
          // en `1fr` gardent le fil d'Ariane au centre exact de la barre, et
          // la grille l'empêche de passer sous les onglets quand elle rétrécit.
          className={`grid shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-2 bg-surface px-2 py-1.5 select-none ${
            agrandie ? "" : "cursor-move"
          }`}
        >
          {/* Les onglets du module actif. */}
          {mod && contenu.type === "module" ? (
            <OngletsBarre
              module={mod}
              actif={ongletActif?.code ?? ""}
              onChoisir={(code) =>
                ouvrir(`${mod.titre} · ${ongletDe(mod, code).titre}`, {
                  type: "module",
                  projetId: contenu.projetId,
                  module: mod.code,
                  onglet: code,
                })
              }
            />
          ) : (
            <span data-tauri-drag-region={systeme || undefined} />
          )}

          {/* Où l'on est : le projet, puis l'onglet — **au centre**. Plusieurs
              fenêtres de projets différents se ressemblent toutes ; sans le
              nom, rien ne dit laquelle on regarde. */}
          <p
            data-tauri-drag-region={systeme || undefined}
            // Le texte laisse passer le clic : c'est le `<p>` qui porte la
            // zone de déplacement, pas ses enfants.
            className="flex min-w-0 items-center justify-center gap-1.5 text-sm *:pointer-events-none"
          >
            {ongletActif ? (
              <>
                <span className="truncate font-semibold text-fg">
                  {nomProjet ?? page.titre}
                </span>
                <span className="text-muted">›</span>
                <span className="shrink-0 text-muted">{ongletActif.titre}</span>
              </>
            ) : (
              <span className="truncate font-semibold text-fg">{page.titre}</span>
            )}
          </p>

          {/* Les boutons de fenêtre : trois pastilles, **à droite**. */}
          <div className="flex items-center justify-self-end gap-1.5">
            <BoutonFenetre
              couleur="#febc2e"
              titre="Rabattre"
              actif
              onClick={() => rabattre(id)}
            />
            <BoutonFenetre
              couleur="#28c840"
              titre="Agrandir"
              actif
              onClick={() => agrandir(id)}
            />
            <BoutonFenetre
              couleur="#ff5f57"
              titre="Fermer"
              actif={fermable}
              onClick={() => fermer(id)}
            />
          </div>
        </div>
      )}

      {/* Chaque page porte son propre défilement (`WindowsLayer`) : une page
          quittée puis retrouvée revient là où on l'avait laissée. */}
      <div className={`relative min-h-0 flex-1 overflow-hidden ${estListe ? "" : "bg-surface"}`}>
        {children}
      </div>

      {/* Poignées de redimensionnement (mode fenêtré uniquement). */}
      {!plein && (
        <>
          <div
            onMouseDown={demarrerResize("e")}
            className="absolute top-0 right-0 h-full w-1.5 cursor-ew-resize"
          />
          <div
            onMouseDown={demarrerResize("s")}
            className="absolute bottom-0 left-0 h-1.5 w-full cursor-ns-resize"
          />
          <div
            onMouseDown={demarrerResize("se")}
            className="absolute right-0 bottom-0 h-3 w-3 cursor-nwse-resize"
          />
        </>
      )}
    </div>
  );
}

/** Une pastille de fenêtre, à la macOS : ronde, colorée, sans glyphe.
 *
 *  Le `title` porte le sens — sans lui, trois disques de couleur ne disent rien
 *  à qui ne connaît pas la convention, et rien du tout à un lecteur d'écran. */
function BoutonFenetre({
  couleur,
  titre,
  actif,
  onClick,
}: {
  couleur: string;
  titre: string;
  actif: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={titre}
      title={titre}
      disabled={!actif}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onClick}
      className="arrondi h-3 w-3 rounded-full transition disabled:opacity-30"
      style={{ background: couleur }}
    />
  );
}

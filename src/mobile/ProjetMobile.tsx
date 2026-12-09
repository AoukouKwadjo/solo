import { useEffect, useRef, useState } from "react";
import { ArrowLeft, X } from "lucide-react";

import { ErrorBoundary } from "../components/ErrorBoundary";
import { contenuOnglet } from "../features/modules/EcranModule";
import { MODULES } from "../features/modules/declaration";
import { useNotificationsStore } from "../stores/notifications";
import { useProjetsStore } from "../stores/projects";
import { BoutonAppMobile } from "./BoutonAppMobile";
import { BoutonTheme } from "./BoutonTheme";
import { IconeProjet } from "./ListeMobile";
import { adresseProjet, aller } from "./route";

interface Props {
  projetId: number;
  module: string | null;
  onglet: string | null;
}

/** Un projet ouvert sur téléphone.
 *
 *  ```
 *  ┌──────────────────────────────┐
 *  │ ←  [icône] PIFE        ☾     │  en-tête à la couleur du module
 *  ├──────────────────────────────┤
 *  │                              │
 *  │   la même page qu'au bureau  │  `contenuOnglet` — rien de redessiné
 *  │                        ┌──┐  │
 *  │                        │◉ │  │  bouton flottant : les modules, en
 *  ├────────────────────────┴──┴──┤  menu qui se déplie vers le haut
 *  │ (Fiche) (Mémoire) (Questions)│  onglets du module, sous le pouce
 *  └──────────────────────────────┘
 *  ```
 *
 *  Tous les onglets y sont : ce qui agit sur la machine lui est proposé par la
 *  file d'attente. */
export function ProjetMobile({ projetId, module, onglet }: Props) {
  const modules = MODULES;
  const projet = useProjetsStore((s) => s.items.find((p) => p.id === projetId) ?? null);
  const chargement = useProjetsStore((s) => s.chargement);
  const notifier = useNotificationsStore((s) => s.notifier);

  const m = modules.find((x) => x.code === module) ?? modules[0];
  const o = m.onglets.find((x) => x.code === onglet) ?? m.onglets[0];

  // Chaque onglet visité s'empile : « retour » ramène à l'onglet d'avant.
  const naviguer = (codeModule: string, codeOnglet?: string) => {
    const cible = modules.find((x) => x.code === codeModule);
    if (!cible || (codeOnglet && !cible.onglets.some((x) => x.code === codeOnglet))) {
      notifier(`« ${codeOnglet ?? codeModule} » : cette page n'existe pas.`, "info");
      return;
    }
    aller(adresseProjet(projetId, cible.code, codeOnglet ?? cible.onglets[0].code));
  };

  // L'onglet actif reste visible quand la rangée de pastilles défile.
  const rangee = useRef<HTMLDivElement>(null);
  useEffect(() => {
    rangee.current
      ?.querySelector<HTMLElement>("[data-actif='true']")
      ?.scrollIntoView({ inline: "center", block: "nearest" });
  }, [o.code]);

  // Changer de page remonte en haut : on ne retombe pas au milieu d'une autre.
  const zone = useRef<HTMLDivElement>(null);
  useEffect(() => {
    zone.current?.scrollTo({ top: 0 });
  }, [m.code, o.code]);

  useEffect(() => {
    if (projet) document.title = `${projet.nom} · ${o.titre} — Solo`;
    return () => {
      document.title = "Solo";
    };
  }, [projet, o.titre]);

  if (!projet) {
    return (
      <div className="flex min-h-dvh flex-col items-center justify-center gap-4 bg-bg p-6 text-center text-fg">
        <p className="text-sm text-muted">
          {chargement ? "Chargement du projet…" : "Ce projet n'existe pas, ou plus."}
        </p>
        <button
          type="button"
          onClick={() => aller("#/", true)}
          className="rounded-full bg-indigo-600 px-4 py-2 text-sm font-medium text-white"
        >
          Revenir aux projets
        </button>
      </div>
    );
  }

  return (
    // `h-dvh` et non `h-screen` : sur téléphone, la barre d'adresse qui se
    // replie changerait la hauteur sous le doigt.
    <div className="flex h-dvh flex-col overflow-hidden bg-bg text-fg">
      <header
        className="shrink-0 pt-[env(safe-area-inset-top)] text-white shadow-md transition-colors"
        style={{ background: m.couleur }}
      >
        <div className="flex items-center gap-2 px-2 py-2">
          <button
            type="button"
            onClick={() => aller("#/")}
            aria-label="Revenir aux projets"
            className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full active:bg-white/15"
          >
            <ArrowLeft className="h-5 w-5" />
          </button>
          <IconeProjet projet={projet} taille="sm" />
          <div className="min-w-0 flex-1">
            <p className="truncate text-base leading-tight font-semibold">{projet.nom}</p>
            <p className="truncate text-xs text-white/75">{m.titre}</p>
          </div>
          <BoutonAppMobile seulementMiseAJour clair />
          <BoutonTheme clair />
        </div>

      </header>

      {/* La zone a une hauteur bornée, comme la fenêtre du bureau : les pages
          qui s'étirent (`h-full`) et les diagrammes s'y retrouvent, et prennent
          toute la place — le bouton flottant se pose PAR-DESSUS, dans son
          encoche, sans rien réserver. */}
      <div className="relative min-h-0 flex-1">
        <main ref={zone} className="h-full overflow-y-auto overscroll-contain">
          <ErrorBoundary key={`${m.code}/${o.code}`}>
            {contenuOnglet(m.code, o.code, projetId, naviguer)}
          </ErrorBoundary>
        </main>

        <MenuModules modules={modules} actif={m} icone={o.icone} onChoisir={(c) => naviguer(c)} />
      </div>

      {/* Les onglets du module, sous le pouce. */}
      <nav
        aria-label={`Onglets du module ${m.titre}`}
        className="shrink-0 border-t border-bord bg-surface pb-[env(safe-area-inset-bottom)]"
      >
        <div
          ref={rangee}
          role="tablist"
          className="flex gap-2 overflow-x-auto px-3 py-2.5 [scrollbar-width:none]"
        >
          {m.onglets.map((x) => {
            const actif = x.code === o.code;
            const Icone = x.icone;
            return (
              <button
                key={x.code}
                type="button"
                role="tab"
                aria-selected={actif}
                data-actif={actif}
                onClick={() => naviguer(m.code, x.code)}
                className={`arrondi inline-flex shrink-0 items-center gap-1.5 rounded-full px-3.5 py-2 text-sm font-medium transition ${
                  actif ? "text-white shadow" : "bg-surface2 text-fg active:bg-fg/10"
                }`}
                style={actif ? { background: m.couleur } : undefined}
              >
                <Icone className="h-4 w-4" />
                {x.titre}
              </button>
            );
          })}
        </div>
      </nav>
    </div>
  );
}

/** Les modules, dans un bouton flottant qui se déplie vers le haut. Son visage
 *  est l'icône de l'onglet courant, sur la couleur du module : on sait où l'on
 *  est avant même de l'ouvrir. */
function MenuModules({
  modules,
  actif,
  icone: IconeCourante,
  onChoisir,
}: {
  modules: typeof MODULES;
  actif: (typeof MODULES)[number];
  icone: (typeof MODULES)[number]["onglets"][number]["icone"];
  onChoisir: (code: string) => void;
}) {
  const [ouvert, setOuvert] = useState(false);

  useEffect(() => {
    if (!ouvert) return;
    const surTouche = (e: KeyboardEvent) => e.key === "Escape" && setOuvert(false);
    window.addEventListener("keydown", surTouche);
    return () => window.removeEventListener("keydown", surTouche);
  }, [ouvert]);

  return (
    <>
      {ouvert && (
        <div
          aria-hidden
          className="fixed inset-0 z-30 bg-black/30 backdrop-blur-[1px]"
          onClick={() => setOuvert(false)}
        />
      )}
      {/* L'encoche : un anneau de la couleur du fond, de même épaisseur tout
          autour du bouton (cercle concentrique), prolongé jusqu'au coin
          bas-droit par un carré — le cadre recouvert semble découpé autour du
          bouton, à distance égale partout. */}
      <div className="absolute right-0 bottom-0 z-40">
        <div aria-hidden className="absolute right-0 bottom-0 h-10 w-10 bg-bg" />
        <div className="arrondi relative rounded-full bg-bg p-3">
        {ouvert && (
          // Le menu monte AU-DESSUS de l'encoche : il ne l'agrandit pas.
          <ul
            role="menu"
            aria-label="Modules du projet"
            className="absolute right-3 bottom-full mb-1 flex w-max flex-col items-end gap-2"
          >
            {modules.map((x, i) => {
              const Icone = x.icone;
              const courant = x.code === actif.code;
              return (
                <li
                  key={x.code}
                  // Les entrées montent l'une après l'autre, depuis le bouton.
                  className="animate-[monter_160ms_ease-out_both]"
                  style={{ animationDelay: `${(modules.length - 1 - i) * 25}ms` }}
                >
                  <button
                    type="button"
                    role="menuitem"
                    aria-current={courant ? "page" : undefined}
                    onClick={() => {
                      setOuvert(false);
                      onChoisir(x.code);
                    }}
                    className="flex items-center gap-3"
                  >
                    <span
                      className={`arrondi rounded-full px-3 py-1.5 text-sm font-medium shadow-md ${
                        courant ? "text-white" : "bg-surface text-fg"
                      }`}
                      style={courant ? { background: x.couleur } : undefined}
                    >
                      {x.titre}
                    </span>
                    <span
                      className="arrondi flex h-11 w-11 items-center justify-center rounded-full text-white shadow-lg"
                      style={{ background: x.couleur }}
                    >
                      <Icone className="h-5 w-5" />
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
        <button
          type="button"
          onClick={() => setOuvert((v) => !v)}
          aria-expanded={ouvert}
          aria-haspopup="menu"
          aria-label={ouvert ? "Fermer le menu des modules" : `Modules — actuellement ${actif.titre}`}
          className="arrondi flex h-14 w-14 items-center justify-center rounded-full text-white shadow-lg transition active:scale-95"
          style={{ background: actif.couleur }}
        >
          {ouvert ? <X className="h-6 w-6" /> : <IconeCourante className="h-6 w-6" />}
        </button>
        </div>
      </div>
    </>
  );
}

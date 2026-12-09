import { useEffect } from "react";
import { ArrowLeft } from "lucide-react";

import { ErrorBoundary } from "../components/ErrorBoundary";
import { EcranModule } from "../features/modules/EcranModule";
import { OngletsBarre } from "../features/modules/OngletsBarre";
import { MODULES } from "../features/modules/declaration";
import { useProjetsStore } from "../stores/projects";
import { BoutonTheme } from "./BoutonTheme";
import { adresseProjet, aller } from "./route";

interface Props {
  projetId: number;
  module: string | null;
  onglet: string | null;
}

/** Un projet ouvert dans le client web, sur un écran large : la fenêtre de
 *  projet du bureau, telle quelle — onglets en pastilles dans la barre du haut,
 *  « projet › onglet » au centre, modules dans la colonne de droite.
 *
 *  ```
 *  ┌──────────────────────────────────────────────────────────┐
 *  │ (Fiche)(Mémoire)(Questions)    PIFE › Fiche        ← ☾   │
 *  ├──────────────────────────────────────────────────────┬───┤
 *  │                                                      │ ◉ │
 *  │          la même page qu'au bureau                   │ ◉ │  modules
 *  │                                                      │ ◉ │
 *  └──────────────────────────────────────────────────────┴───┘
 *  ```
 *
 *  Ce qui change : à la place des pastilles de fenêtre, un retour à la liste et
 *  le thème — une page web n'a rien à rabattre. */
export function ProjetLarge({ projetId, module, onglet }: Props) {
  const modules = MODULES;
  const projet = useProjetsStore((s) => s.items.find((p) => p.id === projetId) ?? null);
  const chargement = useProjetsStore((s) => s.chargement);

  const m = modules.find((x) => x.code === module) ?? modules[0];
  const o = m.onglets.find((x) => x.code === onglet) ?? m.onglets[0];

  // Un onglet absent d'ici (il agit sur la machine) : la navigation de la page
  // l'ignore — `EcranModule` ne propose que ce qui est dans `modules`.
  const naviguer = (codeModule: string, codeOnglet?: string) => {
    const cible = modules.find((x) => x.code === codeModule);
    if (!cible) return;
    const og = cible.onglets.find((x) => x.code === codeOnglet) ?? cible.onglets[0];
    aller(adresseProjet(projetId, cible.code, og.code));
  };

  useEffect(() => {
    if (projet) document.title = `${projet.nom} · ${o.titre} — Solo`;
    return () => {
      document.title = "Solo";
    };
  }, [projet, o.titre]);

  if (!projet) {
    return (
      <div className="flex h-dvh flex-col items-center justify-center gap-4 bg-bg p-6 text-center text-fg">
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
    <div className="flex h-dvh flex-col overflow-hidden bg-surface text-fg">
      {/* La barre de titre du bureau : onglets · fil d'Ariane · actions. Les
          deux bords en `1fr` gardent le fil d'Ariane au centre exact. */}
      <div className="grid shrink-0 grid-cols-[1fr_auto_1fr] items-center gap-2 bg-surface px-2 py-1.5">
        <div className="min-w-0 overflow-x-auto [scrollbar-width:none]">
          <OngletsBarre module={m} actif={o.code} onChoisir={(code) => naviguer(m.code, code)} />
        </div>
        <p className="flex min-w-0 items-center justify-center gap-1.5 text-sm">
          <span className="truncate font-semibold text-fg">{projet.nom}</span>
          <span className="text-muted">›</span>
          <span className="shrink-0 text-muted">{o.titre}</span>
        </p>
        <div className="flex items-center justify-self-end gap-1">
          <button
            type="button"
            onClick={() => aller("#/")}
            title="Revenir aux projets"
            aria-label="Revenir aux projets"
            className="arrondi flex h-8 items-center gap-1.5 rounded-full px-3 text-xs font-medium text-muted transition hover:bg-fg/10 hover:text-fg"
          >
            <ArrowLeft className="h-4 w-4" />
            Projets
          </button>
          <BoutonTheme />
        </div>
      </div>

      <div className="relative min-h-0 flex-1 overflow-hidden bg-surface">
        <ErrorBoundary key={`${m.code}/${o.code}`}>
          <EcranModule
            projetId={projetId}
            module={m.code}
            onglet={o.code}
            modules={modules}
            onNaviguer={naviguer}
          />
        </ErrorBoundary>
      </div>
    </div>
  );
}

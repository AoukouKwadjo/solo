import { useEffect, useState } from "react";
import { PanelLeftOpen } from "lucide-react";
import { Badge, Button, ScrollArea } from "../../components/ui";
import { presentationApi } from "../../lib/bridge-api";
import type { ModuleGraphique, OngletModule } from "./declaration";

// La sidebar de **contexte local**, à l'extrême gauche.
//
//   fermée                 survolée
//   ┌──┐                   ┌────────────────────┐
//   │▶ │                   │ ▶  Contexte local  │
//   │  │                   │                    │
//   │  │                   │  ( branches      ) │
//   │  │                   │  ( commits       ) │
//   └──┘                   └────────────────────┘
//
// ## Ce qu'elle montre
//
// Les **composants déclarés** de la page ouverte — ce que le contexte local dit
// d'afficher ici, après cascade socle → projet (`intra-contexte-local`, S62).
// C'est littéralement « ce qui agit sur la page ouverte » : changer cette liste
// change ce que la page montre.
//
// Elle ne les **choisit** pas : elle les lit. Le contexte local se déclare, il
// ne se règle pas depuis un écran — sinon un réglage pris ici contaminerait le
// socle sans que personne sache lequel des deux a bougé (`intra-proposition-portee`).
//
// ## Repliée **totalement**
//
// Contrairement à la nav droite, qui garde ses icônes visibles, celle-ci se
// réduit à une seule poignée en haut à gauche. C'est du contexte : on le
// consulte, on ne navigue pas dedans.
//
// Elle s'ouvre au survol de la **poignée**, pas de la colonne entière — une
// colonne de 12 px déclenchée au passage s'ouvrirait chaque fois qu'on vise la
// zone de contenu.

const FERMEE = 34;
const OUVERTE = 230;

interface Composant {
  module_code: string;
  page_code: string;
  sujet_code: string;
  ordre: number;
  projet_id: number | null;
  actif: boolean;
}

interface Props {
  projetId: number;
  module: ModuleGraphique;
  onglet: OngletModule;
}

export function LeftNav({ projetId, module, onglet }: Props) {
  const [ouverte, setOuverte] = useState(false);
  const [composants, setComposants] = useState<Composant[] | null>(null);

  useEffect(() => {
    let vivant = true;
    presentationApi
      .contexteLocalPage(projetId, module.code, onglet.code)
      .then((c) => vivant && setComposants(c as Composant[]))
      .catch(() => vivant && setComposants([]));
    return () => {
      vivant = false;
    };
  }, [projetId, module.code, onglet.code]);

  return (
    <aside
      aria-label="Contexte local"
      className="relative shrink-0 overflow-hidden border-r border-bord bg-surface transition-[width] duration-200"
      style={{ width: ouverte ? OUVERTE : FERMEE }}
      onMouseLeave={() => setOuverte(false)}
    >
      <div className="flex items-center gap-2 px-2 py-2">
        <Button
          color="light"
          size="xs"
          aria-label="Ouvrir le contexte local"
          aria-expanded={ouverte}
          title="Contexte local — ce que cette page déclare montrer"
          onMouseEnter={() => setOuverte(true)}
          // Le clavier ouvre aussi : sans ça, une poignée au survol seul serait
          // inatteignable sans souris.
          onFocus={() => setOuverte(true)}
          onClick={() => setOuverte((o) => !o)}
          className="arrondi h-6 w-6 shrink-0 rounded p-0"
        >
          <PanelLeftOpen className="h-4 w-4" />
        </Button>
        {ouverte && (
          <span className="truncate text-[11px] font-semibold tracking-wide text-muted uppercase">
            Contexte local
          </span>
        )}
      </div>

      {ouverte && (
        // `ScrollArea` (Radix) plutôt qu'un `overflow-y-auto` brut : la barre
        // de défilement reste dans le vocabulaire visuel du reste de l'app
        // (`src/components/ui/surcouches.tsx`), au lieu d'être celle de l'OS.
        <ScrollArea className="h-[calc(100%-2.5rem)] px-2 pb-3">
          <div className="space-y-1.5">
            <p className="px-1 pb-1 text-[11px] text-muted">
              {module.titre} · {onglet.titre}
            </p>

            {composants === null ? (
              <p className="px-1 text-xs text-muted">Chargement…</p>
            ) : composants.length === 0 ? (
              <p className="px-1 text-xs text-muted italic">
                Cette page ne déclare aucun composant. Elle est rendue par un
                onglet écrit à la main, pas encore par le contexte local.
              </p>
            ) : (
              composants.map((c) => (
                <div
                  key={c.sujet_code}
                  className="flex items-center gap-2 border border-bord bg-surface2 px-2 py-1.5"
                >
                  <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-fg">
                    {c.sujet_code}
                  </span>
                  {/* La portée dit qui décide : le socle pour tous, ou ce
                      projet seul. C'est la cascade de S62, rendue lisible. */}
                  <Badge color={c.projet_id === null ? "gray" : "indigo"} size="sm">
                    {c.projet_id === null ? "socle" : "projet"}
                  </Badge>
                </div>
              ))
            )}
          </div>
        </ScrollArea>
      )}
    </aside>
  );
}

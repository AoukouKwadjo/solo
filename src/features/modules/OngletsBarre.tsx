import { Badge, Tabs, TabsList, TabsTrigger } from "../../components/ui";
import type { ModuleGraphique } from "./declaration";

/** Les onglets d'un module, en pastilles : ceux de la barre de titre d'une
 *  fenêtre de projet (`FenetreInterne`), et ceux du client web en écran large
 *  (`src/mobile/ProjetLarge`). Une seule version, pour que les deux ne
 *  divergent pas.
 *
 *  `Tabs` et `Badge` viennent des primitives du dépôt — bâties sur
 *  `@radix-ui/react-tabs` : le clavier et les rôles ARIA sont déjà là. */
export function OngletsBarre({
  module: mod,
  actif,
  onChoisir,
}: {
  module: ModuleGraphique;
  actif: string;
  onChoisir: (onglet: string) => void;
}) {
  return (
    <Tabs value={actif} onValueChange={onChoisir} className="min-w-0">
      <TabsList variante="badge" aria-label={`Onglets du module ${mod.titre}`} className="gap-1">
        {mod.onglets.map((x) => {
          const estActif = x.code === actif;
          const Icone = x.icone;
          return (
            <TabsTrigger
              key={x.code}
              value={x.code}
              variante="badge"
              // Dans une barre de titre, un clic sur un onglet ne déplace pas
              // la fenêtre.
              onMouseDown={(e) => e.stopPropagation()}
              className="arrondi rounded-full p-0 data-[state=active]:bg-transparent"
            >
              <Badge
                size="sm"
                className="arrondi gap-1.5 rounded-full px-2.5 py-1 text-xs transition"
                style={
                  estActif
                    ? {
                        background: mod.couleur,
                        color: "#fff",
                        boxShadow: "inset 0 2px 4px rgba(0,0,0,0.35), 0 1px 0 rgba(255,255,255,0.45)",
                      }
                    : undefined
                }
              >
                <Icone className="h-3.5 w-3.5" />
                {x.titre}
              </Badge>
            </TabsTrigger>
          );
        })}
      </TabsList>
    </Tabs>
  );
}

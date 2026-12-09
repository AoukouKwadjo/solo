import { Bulle, Tabs, TabsList, TabsTrigger } from "../../components/ui";
import type { ModuleGraphique } from "./declaration";

// La navigation des modules, **à droite**, toujours repliée.
//
//   la colonne           au survol d'une pastille
//   ┌──────┐
//   │ (📁) │       ┌─────────────┐
//   │ (🔀) │  ◀──  │ (🔀  Git  ) │   la tuile du module, en bulle
//   │ (👤) │       └─────────────┘
//   └──────┘
//
// ## Pourquoi la colonne ne se déplie plus
//
// Elle s'élargissait au survol : passer la souris pour aller vers le bord de la
// fenêtre poussait le contenu, et un tableau qui saute sous le pointeur se
// relit. Désormais la colonne garde sa largeur, et c'est la **tuile** du module
// survolé — la même qu'avant, icône et nom — qui s'affiche par-dessus, à gauche.
//
// ## Une seule géométrie pour tous les items
//
// Tous les items ont la même boîte et le même badge. L'actif ne diffère que par
// sa peau : fond blanc et bordure, au lieu du fond plein. La bordure de 2 px est
// **toujours là** — transparente sur les inactifs — sinon l'actif grandirait de
// 4 px en devenant actif et toute la colonne bougerait.
//
// ## D'où viennent les composants
//
// `Tabs` / `TabsList` / `TabsTrigger` sont les primitives du dépôt, bâties sur
// **`@radix-ui/react-tabs`** (`orientation="vertical"` : ↑ ↓ au clavier).
// `Bulle` est la mécanique d'infobulle de Radix : elle s'ouvre au survol **et**
// au focus clavier, sans quoi tabuler ici ferait lire des icônes sans nom.

/** La pastille : un disque exact. */
const PASTILLE = 44;
/** Largeur de la colonne. */
const LARGEUR = 68;

interface Props {
  modules: ModuleGraphique[];
  actif: string;
  onChoisir: (code: string) => void;
}

export function RightNav({ modules, actif, onChoisir }: Props) {
  return (
    <Tabs
      value={actif}
      onValueChange={onChoisir}
      orientation="vertical"
      className="shrink-0 bg-surface"
      style={{ width: LARGEUR }}
    >
      <TabsList
        variante="badge"
        aria-label="Modules"
        // `TabsList` est horizontale et `overflow-x-auto` par défaut : les deux
        // sont retournés ici.
        className="h-full w-full flex-col items-center gap-2 overflow-x-visible overflow-y-auto px-0.5 py-3"
      >
        {modules.map((m) => {
          const estActif = m.code === actif;
          return (
            <Bulle key={m.code} cote="left" contenu={<Tuile module={m} actif={estActif} />}>
              <TabsTrigger
                value={m.code}
                variante="badge"
                aria-label={m.titre}
                className="arrondi shrink-0 rounded-full p-0 data-[state=active]:bg-transparent"
              >
                <Tuile module={m} actif={estActif} repliee />
              </TabsTrigger>
            </Bulle>
          );
        })}
      </TabsList>
    </Tabs>
  );
}

/** La tuile d'un module — repliée (le disque de la colonne) ou entière (icône
 *  et nom, celle de la bulle). Une seule fonction pour les deux, pour que la
 *  bulle montre exactement le module qu'on survole, aux mêmes couleurs. */
function Tuile({
  module: m,
  actif,
  repliee = false,
}: {
  module: ModuleGraphique;
  actif: boolean;
  repliee?: boolean;
}) {
  const Icone = m.icone;
  return (
    <span
      className={`arrondi flex items-center rounded-full border-2 ${
        repliee ? "justify-center" : "justify-start gap-2.5 px-3 py-2.5 shadow-lg"
      }`}
      style={{
        borderColor: actif ? m.couleur : "transparent",
        background: actif ? "var(--c-surface)" : m.couleur,
        color: actif ? m.couleur : "#fff",
        ...(repliee ? { height: PASTILLE, width: PASTILLE } : {}),
      }}
    >
      <Icone className="h-4.5 w-4.5 shrink-0" strokeWidth={2.2} />
      {!repliee && (
        <span className="text-xs font-semibold whitespace-nowrap">{m.titre}</span>
      )}
    </span>
  );
}

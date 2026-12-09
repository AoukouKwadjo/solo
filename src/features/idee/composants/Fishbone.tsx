// Diagramme d'Ishikawa (arête de poisson) fait main en SVG — Mermaid ne sait pas
// le rendre. Piloté par la connaissance : props `{ probleme, branches:[{nom,
// causes:[…]}] }`. En mode `augmente`, chaque cause qui a donné lieu à un
// How-How (rapprochement par `cle`) porte une petite card d'action greffée.
//
interface Cause {
  nom: string;
  /** Sous-causes (arêtes secondaires greffées sur l'os de la cause). */
  enfants?: Cause[];
  /** Actions How-How greffées (mode augmenté), rapprochées par `cle`. */
  actions?: string[];
}
interface Branche {
  nom: string;
  causes: Cause[];
}

export interface FishboneData {
  probleme: string;
  branches: Branche[];
}

// Palette par branche (tokens neutres + accents), façon maquette.
const COULEURS = [
  "#84cc16", // lime
  "#0ea5e9", // sky
  "#f59e0b", // amber
  "#a855f7", // violet
  "#ef4444", // red
  "#14b8a6", // teal
];

// Géométrie ADAPTATIVE : la taille du SVG suit le contenu pour éviter tout
// chevauchement. L'espacement entre branches (largeur) est piloté par la branche
// la PLUS dense (max de causes), et appliqué UNIFORMÉMENT à toutes ; la hauteur
// d'un demi-plan suit la pile de sous-causes la plus haute. Ainsi, si une seule
// branche a beaucoup de sous-branches, tout le diagramme s'aère d'autant.

const LARGEUR_MIN_BRANCHE = 260; // écart horizontal plancher entre 2 branches
const H_SOUS_CAUSE = 18; // hauteur d'une ligne de sous-cause empilée
const H_CAUSE = 38; // hauteur verticale réservée à un libellé de cause (anti-chevauchement)
const RIB_CAUSE = 120; // longueur du rib horizontal d'une cause (allongé)
const RIB_SOUS = 30; // longueur oblique d'un rib de sous-cause (allongé)
const TETE_RX = 78; // demi-largeur de la tête (ovale du problème)
const GAP_TETE = 160; // marge de sécurité entre la dernière arête (et ses ribs) et la tête
const MARGE_GAUCHE = 150; // amorce de l'épine à gauche

/** Nombre de causes d'une branche (pour dimensionner sa longueur d'os). */
function nbCauses(b: Branche): number {
  return Array.isArray(b.causes) ? b.causes.length : 0;
}

/** Pile de sous-causes la plus haute d'une branche (pour la hauteur du demi-plan). */
function maxSousCauses(b: Branche): number {
  return (b.causes ?? []).reduce(
    (m, c) => Math.max(m, c.enfants?.length ?? 0),
    0,
  );
}

export function Fishbone({
  data,
  augmente = false,
}: {
  data: FishboneData;
  augmente?: boolean;
}) {
  const branches = Array.isArray(data.branches) ? data.branches : [];
  const n = branches.length;

  const maxCauses = branches.reduce((m, b) => Math.max(m, nbCauses(b)), 1);

  // Écart horizontal entre deux branches successives : assez pour loger les
  // libellés de causes (ribs latéraux, ~96 px + texte) sans empiéter sur la
  // branche voisine. Les branches alternent haut/bas, donc deux voisines de même
  // côté sont espacées de 2 × cet écart.
  const paires = Math.max(1, Math.ceil(n / 2));
  // ×2 : espacement doublé entre arêtes successives (demandé), pour bien aérer.
  const espaceBranche = 2 * Math.max(LARGEUR_MIN_BRANCHE, RIB_CAUSE + 150);

  // Hauteur DÉPLIÉE du bras d'une branche (de la boîte jusqu'à l'épine). Deux
  // causes consécutives du MÊME côté sont espacées de 2 pas de `t` le long du
  // bras ; pour qu'elles ne se chevauchent jamais verticalement, la chute totale
  // du bras doit valoir ~ (nbCauses+1) × (½ budget vertical par cause). Le budget
  // par cause inclut sa pile de sous-causes. On dimensionne sur la branche la plus
  // fournie → espacement UNIFORME sur tout le diagramme.
  const maxPile = branches.reduce((m, b) => Math.max(m, maxSousCauses(b)), 0);
  const budgetCause = H_CAUSE + maxPile * H_SOUS_CAUSE;
  // Bras ALLONGÉ : plus haut que le strict minimum anti-chevauchement pour des
  // arêtes bien lisibles (facteur 1.35 + plancher relevé).
  const brasBranche = Math.max(220, (maxCauses + 1) * (budgetCause / 2) * 1.35 + 50);

  // Décalage horizontal de l'os de branche (box → épine). FIXE relativement à la
  // hauteur du bras → inclinaison CONSTANTE et modérée (~60°) pour toutes les
  // branches, quelle que soit leur densité. C'est ce qui donne l'aspect « arête ».
  const osDX = brasBranche * 0.62;

  // Marge au-dessus des boîtes (les sous-causes montent au-dessus de l'os de cause).
  const margeBoite = 70 + maxPile * H_SOUS_CAUSE;

  // Demi-plan = bras + marge boîte/sous-causes. H total = 2 × demi-plan.
  const demiPlan = Math.max(220, brasBranche + margeBoite);

  const H = demiPlan * 2;
  const EPINE_Y = H / 2;

  /** Attache d'une branche sur l'épine, alternée haut/bas, espacée uniformément. */
  const ancrageBranche = (i: number): { x: number; haut: boolean } => {
    const haut = i % 2 === 0;
    const rang = Math.floor(i / 2);
    const x = MARGE_GAUCHE + (rang + 1) * espaceBranche;
    return { x, haut };
  };

  // Boîtes de branche placées à `brasBranche` de l'épine (chute suffisante pour
  // que les causes s'étagent sans se chevaucher).
  const yHaut = EPINE_Y - brasBranche;
  const yBas = EPINE_Y + brasBranche;

  // Point où la DERNIÈRE arête rejoint l'épine (bone le plus à droite). La tête du
  // poisson doit démarrer APRÈS ce point + une marge → aucune arête ne passe
  // derrière la tête, quelle que soit la largeur des bras.
  const xDerniereAttache = MARGE_GAUCHE + paires * espaceBranche + osDX;
  const TETE_X = xDerniereAttache + GAP_TETE; // pointe de flèche / attache de la tête
  const L = TETE_X + 2 * TETE_RX + 24; // place pour l'ovale complet de la tête

  return (
    <div className="min-h-[50vh] w-full overflow-auto rounded-lg border border-bord bg-surface2 p-3">
      <svg
        viewBox={`0 0 ${L} ${H}`}
        className="mx-auto block"
        width={L}
        height={H}
        style={{ maxWidth: "none" }}
      >
        {/* Épine centrale + flèche vers la tête (le problème). */}
        <defs>
          <marker
            id="fb-arrow"
            markerWidth="10"
            markerHeight="10"
            refX="8"
            refY="3"
            orient="auto"
          >
            <path d="M0,0 L8,3 L0,6 Z" fill="currentColor" />
          </marker>
        </defs>
        <line
          x1={120}
          y1={EPINE_Y}
          x2={TETE_X}
          y2={EPINE_Y}
          className="text-muted"
          stroke="currentColor"
          strokeWidth={3}
          markerEnd="url(#fb-arrow)"
        />

        {/* Tête : le problème (ovale ambré). Centrée après la pointe de flèche, à
            l'écart de la dernière arête (aucun chevauchement). */}
        {(() => {
          const cxTete = TETE_X + TETE_RX;
          return (
            <>
              <ellipse
                cx={cxTete}
                cy={EPINE_Y}
                rx={TETE_RX}
                ry={46}
                fill="#f59e0b"
              />
              <text
                x={cxTete}
                y={EPINE_Y}
                textAnchor="middle"
                dominantBaseline="central"
                className="fill-white"
                style={{ fontSize: 13, fontWeight: 700 }}
              >
                {decouper(data.probleme, 14).map((ligne, i, arr) => (
                  <tspan
                    key={i}
                    x={cxTete}
                    dy={i === 0 ? -(arr.length - 1) * 8 : 16}
                  >
                    {ligne}
                  </tspan>
                ))}
              </text>
            </>
          );
        })()}

        {branches.map((branche, i) => {
          const { x, haut } = ancrageBranche(i);
          const couleur = COULEURS[i % COULEURS.length];
          const yBoite = haut ? yHaut : yBas;
          const yEpine = EPINE_Y;
          return (
            <g key={i}>
              {/* Os de branche : diagonale à inclinaison CONSTANTE (box → épine),
                  décalée de `osDX` horizontalement. Les causes s'étagent le long
                  de cet os ; leurs ribs latéraux portent les libellés. */}
              <line
                x1={x}
                y1={haut ? yBoite + 18 : yBoite - 18}
                x2={x + osDX}
                y2={yEpine}
                stroke={couleur}
                strokeWidth={2.5}
              />
              {/* Étiquette de branche (catégorie de causes) : largeur AJUSTÉE au
                  texte (plus de troncature type « Technique & Plateform »). */}
              {(() => {
                const wLabel = largeurLabel(branche.nom);
                return (
                  <>
                    <rect
                      x={x - wLabel / 2}
                      y={yBoite - 16}
                      width={wLabel}
                      height={32}
                      rx={4}
                      fill={couleur}
                    />
                    <text
                      x={x}
                      y={yBoite}
                      textAnchor="middle"
                      dominantBaseline="central"
                      className="fill-white"
                      style={{ fontSize: 12, fontWeight: 600 }}
                    >
                      {branche.nom}
                    </text>
                  </>
                );
              })()}

              {/* Causes : ribs horizontaux étagés le long de l'os de branche.
                  `t` interpole entre la boîte (près de 0) et l'épine (près de 1). */}
              {branche.causes.map((cause, j) => {
                const t = (j + 1) / (branche.causes.length + 1);
                const y1Os = haut ? yBoite + 18 : yBoite - 18;
                const bx = x + osDX * t;
                const by = y1Os + (yEpine - y1Os) * t;
                const dir = j % 2 === 0 ? -1 : 1;
                return (
                  <g key={j}>
                    <line
                      x1={bx}
                      y1={by}
                      x2={bx + dir * RIB_CAUSE}
                      y2={by}
                      stroke={couleur}
                      strokeWidth={1.5}
                    />
                    <text
                      x={bx + dir * (RIB_CAUSE + 6)}
                      y={by}
                      textAnchor={dir < 0 ? "end" : "start"}
                      dominantBaseline="central"
                      className="fill-fg"
                      style={{ fontSize: 11 }}
                    >
                      {cause.nom}
                    </text>
                    {/* Sous-causes : petites arêtes greffées sur l'os de la cause,
                        EMPILÉES verticalement (une par ligne) pour ne pas se
                        chevaucher. Elles montent au-dessus de l'os de cause. */}
                    {cause.enfants?.map((sous, m) => {
                      // Point d'attache sur le rib de cause (le long, vers l'extérieur).
                      const ax = bx + dir * (44 + m * 6);
                      // Chaque sous-cause sur sa propre ligne (H_SOUS_CAUSE d'écart).
                      const ey = by - 18 - m * H_SOUS_CAUSE;
                      const ex = ax + dir * RIB_SOUS;
                      return (
                        <g key={m}>
                          <line
                            x1={ax}
                            y1={by}
                            x2={ex}
                            y2={ey}
                            stroke={couleur}
                            strokeWidth={1}
                            opacity={0.6}
                          />
                          <text
                            x={ex + dir * 4}
                            y={ey}
                            textAnchor={dir < 0 ? "end" : "start"}
                            dominantBaseline="central"
                            className="fill-muted"
                            style={{ fontSize: 9 }}
                          >
                            {sous.nom}
                          </text>
                        </g>
                      );
                    })}
                    {/* Mode augmenté : cards d'actions How-How greffées. */}
                    {augmente &&
                      cause.actions?.map((action, k) => (
                        <foreignObject
                          key={k}
                          x={dir < 0 ? bx + dir * 96 - 150 : bx + dir * 96}
                          y={by + 8 + k * 26}
                          width={150}
                          height={24}
                        >
                          <div className="truncate rounded border border-emerald-400/50 bg-emerald-500/10 px-1.5 py-0.5 text-[10px] text-emerald-700 dark:text-emerald-300">
                            → {action}
                          </div>
                        </foreignObject>
                      ))}
                  </g>
                );
              })}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

/** Largeur (px) d'une étiquette de branche ajustée à son libellé (police 12,
 *  gras) + padding horizontal, avec un plancher pour rester lisible. */
function largeurLabel(nom: string): number {
  return Math.max(110, (nom?.length ?? 0) * 7.2 + 28);
}

/** Découpe un libellé en lignes de ~max caractères (pour la tête du poisson). */
function decouper(texte: string, max: number): string[] {
  // Tolère un libellé mal formé (absent/non-string) : on ne crashe pas le rendu.
  const src = typeof texte === "string" ? texte : "";
  const mots = src.split(" ");
  const lignes: string[] = [];
  let courant = "";
  for (const mot of mots) {
    if ((courant + " " + mot).trim().length > max) {
      if (courant) lignes.push(courant.trim());
      courant = mot;
    } else {
      courant = (courant + " " + mot).trim();
    }
  }
  if (courant) lignes.push(courant);
  return lignes.length ? lignes : [src];
}

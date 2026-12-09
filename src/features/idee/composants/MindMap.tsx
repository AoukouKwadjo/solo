// Mind map radiale RÉCURSIVE faite main (SVG) — outil d'exploration des features
// d'une idée : une branche contient des fonctionnalités, qui impliquent d'autres
// fonctionnalités / des existants (plateformes, concurrents) / des outils, sur
// une profondeur arbitraire. Nœud central = cercle ; nœuds = pills arrondies à
// largeur PROPORTIONNELLE au texte, colorées par TYPE ; liens bézier ancrés aux
// bords des pills. Les « implique » transverses (props.relations) = pointillés.
//
// Props : { centre, branches:[ Noeud ] } où
//   Noeud = { nom, type?: feature|existant|outil, code?, enfants?: Noeud[] }
//
// Espacement ADAPTATIF : le layout est calculé à l'espacement MINIMAL (planchers
// V_GAP / H_GAP). Si la taille naturelle tient dans le conteneur, le SVG s'étire
// pour remplir l'espace disponible (les tuiles s'écartent). Sinon, rendu à taille
// naturelle + scroll (planchers respectés).

import { useLayoutEffect, useRef, useState } from "react";

import { cheminsLogo } from "../../../lib/logos";
import { TooltipRiche } from "../../../components/ui";

/** Un bloc de détail riche (rendu par RenduElement : tableau, badge, liste…). */
export interface BlocDetail {
  type: string; // ex. "tableau", "badge", "note", "carte"
  props?: Record<string, unknown>;
  corps?: string;
}

export interface Noeud {
  nom: string;
  type?: string;
  code?: string;
  /** Emoji affiché dans la pill (ex. "🔧"). */
  icone?: string;
  /** Chemin d'image logo servi à la racine (ex. "/tauri.svg"). Prioritaire sur `icone`. */
  logo?: string;
  /** Description courte (markdown), affichée en tête du panneau au clic. */
  description?: string;
  /** Ce que l'élément permet / capacités (liste de puces → badges). */
  capacites?: string[];
  /** Ce qui nous intéresse (liste markdown). */
  interets?: string[];
  /** Points de blocage / limites, notamment pour les besoins de test. */
  blocages?: string[];
  /** Blocs riches libres (tableau, badge…), rendus tels quels par RenduElement. */
  details?: BlocDetail[];
  /** Résultat du tri décidé par Claude : `retenu` / `abandonne` / `probleme`
   *  (feature problématique → part en Ishikawa). `probleme` colore la tuile en
   *  ROUGE, quel que soit son `type`. */
  tri?: string;
  enfants?: Noeud[];
}
export interface MindMapData {
  centre: string;
  branches: Noeud[];
}

/** Lien transverse « implique » (code → code), dessiné en pointillés. */
export interface LienImplique {
  de: string;
  vers: string;
}

const TYPES: Record<string, { fill: string; texte: string }> = {
  feature: { fill: "#0ea5e9", texte: "#fff" },
  existant: { fill: "#64748b", texte: "#fff" },
  outil: { fill: "#f59e0b", texte: "#fff" },
};
const TYPE_DEFAUT = { fill: "#8b5cf6", texte: "#fff" };
// Tuile ROUGE pour une feature marquée « problématique » (part en Ishikawa) —
// prime sur la couleur de type.
const TRI_PROBLEME = { fill: "#ef4444", texte: "#fff" };

/** Un nœud est-il problématique ? (tolère plusieurs libellés que Claude emploie). */
function estProbleme(n: Noeud): boolean {
  const t = typeof n.tri === "string" ? n.tri.toLowerCase() : "";
  return t === "probleme" || t === "problématique" || t === "problematique";
}
const BRANCHES = ["#f59e0b", "#14b8a6", "#f97316", "#8b5cf6", "#0ea5e9", "#84cc16"];

const H_LIGNE = 18; // hauteur d'une ligne de texte dans une pill
const V_PILL = 10; // padding vertical d'une pill (haut + bas répartis)
const V_GAP_MIN = 10; // espace vertical MINIMAL entre feuilles (plancher)
const H_GAP_MIN = 34; // espace horizontal MINIMAL entre niveaux (plancher)
const CHAR_W = 6.2; // largeur approx. d'un caractère à 10.5px
const PAD_X = 15; // padding horizontal dans une pill
const R_CENTRE_MIN = 70; // rayon PLANCHER du nœud central (grandit selon le titre)
const FS_CENTRE = 32; // taille de police du titre central
const CENTRE_MAX_CAR = 11; // caractères par ligne du titre central avant retour
const FS_PILL = 14; // taille de police d'une pill

/** Rayon du cercle central : assez grand pour contenir le titre (multi-lignes),
 *  jamais sous le plancher. Le titre est découpé en lignes de `CENTRE_MAX_CAR`. */
function rayonCentre(centre: string): number {
  const lignes = decouper(centre, CENTRE_MAX_CAR);
  const carMax = Math.max(...lignes.map((l) => l.length), 1);
  // Demi-diagonale du bloc de texte (≈ boîte englobante) + marge intérieure.
  const demiL = (carMax * FS_CENTRE * 0.56) / 2;
  const demiH = (lignes.length * (FS_CENTRE + 4)) / 2;
  const rTexte = Math.hypot(demiL, demiH) + 14;
  return Math.max(R_CENTRE_MIN, rTexte);
}
const LARGEUR_MAX_PILL = 190; // largeur max avant retour à la ligne du libellé

const ICONE_W = 20; // espace réservé à l'icône/logo à gauche du texte

/** Découpe un libellé en ≤ `maxLignes` lignes tenant dans `wTexte` px. Évite les
 *  pills démesurément larges (débordement du cadre) : au-delà, on passe à la ligne. */
function lignesPill(n: Noeud, maxLignes = 2): string[] {
  const reserve = n.icone || n.logo ? ICONE_W : 0;
  const wTexte = LARGEUR_MAX_PILL - PAD_X * 2 - reserve;
  const maxCar = Math.max(6, Math.floor(wTexte / CHAR_W));
  // Tolère un nœud mal formé (nom absent/non-string) : on n'écroule pas le rendu.
  const nom = typeof n.nom === "string" ? n.nom : "";
  const mots = nom.split(" ");
  const lignes: string[] = [];
  let courant = "";
  for (const mot of mots) {
    const essai = courant ? `${courant} ${mot}` : mot;
    if (essai.length > maxCar && courant) {
      lignes.push(courant);
      courant = mot;
    } else {
      courant = essai;
    }
  }
  if (courant) lignes.push(courant);
  if (lignes.length <= maxLignes) return lignes.length ? lignes : [nom || "?"];
  // Trop de lignes : on fusionne le surplus dans la dernière, tronquée avec « … ».
  const gardees = lignes.slice(0, maxLignes);
  const reste = lignes.slice(maxLignes - 1).join(" ");
  gardees[maxLignes - 1] =
    reste.length > maxCar ? `${reste.slice(0, maxCar - 1)}…` : reste;
  return gardees;
}

/** Largeur d'une pill selon son libellé (bornée, tient compte du retour ligne).
 *  Taille FIXE, indépendante du cadre. */
function largeur(n: Noeud): number {
  const lignes = lignesPill(n);
  const plusLongue = Math.max(...lignes.map((l) => l.length));
  const base = plusLongue * CHAR_W + PAD_X * 2;
  const avecIcone = n.icone || n.logo ? base + ICONE_W : base;
  return Math.min(LARGEUR_MAX_PILL, Math.max(70, avecIcone));
}

/** Hauteur (px) d'une pill selon son nombre de lignes de texte. */
function hauteurPill(n: Noeud): number {
  return lignesPill(n).length * H_LIGNE + V_PILL;
}

/** Hauteur (px) du sous-arbre d'un nœud pour un espacement vertical donné. */
function hauteur(n: Noeud, vGap: number): number {
  const enfants = n.enfants ?? [];
  if (enfants.length === 0) return hauteurPill(n) + vGap;
  return enfants.reduce((s, e) => s + hauteur(e, vGap), 0);
}

/** Profondeur max de l'arbre (nombre de niveaux) — pour répartir l'espace horizontal. */
function profondeur(branches: Noeud[]): number {
  const prof = (n: Noeud): number =>
    1 + (n.enfants?.length ? Math.max(...n.enfants.map(prof)) : 0);
  return branches.length ? Math.max(...branches.map(prof)) : 0;
}

/** Nombre de feuilles d'un sous-arbre — pour répartir l'espace vertical. */
function nbFeuillesDe(n: Noeud): number {
  const enfants = n.enfants ?? [];
  return enfants.length ? enfants.reduce((s, e) => s + nbFeuillesDe(e), 0) : 1;
}

interface Place {
  noeud: Noeud;
  cx: number; // centre x de la pill
  cy: number;
  w: number;
  couleur: string;
  parent: Place | null;
}

/** Place récursivement un sous-arbre. `xGauche` = bord d'attaque de la colonne
 *  (côté centre) ; on progresse vers l'extérieur selon `sens`. */
function placer(
  n: Noeud,
  xAttaque: number,
  yTop: number,
  sens: 1 | -1,
  couleur: string,
  parent: Place | null,
  out: Place[],
  vGap: number,
  hGap: number,
): Place {
  const w = largeur(n);
  const cx = xAttaque + (sens * w) / 2;
  const cy = yTop + hauteur(n, vGap) / 2;
  const place: Place = { noeud: n, cx, cy, w, couleur, parent };
  out.push(place);

  // Les enfants démarrent après le bord externe de cette pill + l'espace inter-niveaux.
  const xEnfants = xAttaque + sens * (w + hGap);
  let curseur = yTop;
  for (const e of n.enfants ?? []) {
    placer(e, xEnfants, curseur, sens, couleur, place, out, vGap, hGap);
    curseur += hauteur(e, vGap);
  }
  return place;
}

/** Construit le layout complet pour un espacement (vGap, hGap) donné. La taille
 *  des pills ne change JAMAIS ; seuls les écarts entre elles varient. */
function layout(data: MindMapData, vGap: number, hGap: number) {
  const branchesData = Array.isArray(data.branches) ? data.branches : [];
  const rCentre = rayonCentre(data.centre);
  const droite = branchesData.filter((_, i) => i % 2 === 0);
  const gauche = branchesData.filter((_, i) => i % 2 === 1);
  const hD = droite.reduce((s, b) => s + hauteur(b, vGap), 0);
  const hG = gauche.reduce((s, b) => s + hauteur(b, vGap), 0);
  const H = Math.max(hD, hG, rCentre * 2, 140) + 40;
  const CY = H / 2;
  const CX = 0;

  const places: Place[] = [];
  let cur = CY - hD / 2;
  droite.forEach((b, i) => {
    placer(b, rCentre + hGap, cur, 1, BRANCHES[(i * 2) % BRANCHES.length], null, places, vGap, hGap);
    cur += hauteur(b, vGap);
  });
  cur = CY - hG / 2;
  gauche.forEach((b, i) => {
    placer(b, -(rCentre + hGap), cur, -1, BRANCHES[(i * 2 + 1) % BRANCHES.length], null, places, vGap, hGap);
    cur += hauteur(b, vGap);
  });

  const minX = Math.min(CX - rCentre, ...places.map((p) => p.cx - p.w / 2)) - 16;
  const maxX = Math.max(CX + rCentre, ...places.map((p) => p.cx + p.w / 2)) + 16;
  return { places, H, CX, CY, minX, maxX, rCentre };
}

/** Bézier horizontale ancrée : de x1,y1 (bord d'une pill) à x2,y2 (bord de l'autre). */
function courbe(x1: number, y1: number, x2: number, y2: number): string {
  const mx = (x1 + x2) / 2;
  return `M ${x1},${y1} C ${mx},${y1} ${mx},${y2} ${x2},${y2}`;
}

/** Niveau d'une tuile (0 = branche racine attachée au centre). Plus le niveau est
 *  profond, plus la ligne vers le parent est épaisse. */
function niveauDe(p: Place): number {
  let d = 0;
  let cur = p.parent;
  while (cur) {
    d += 1;
    cur = cur.parent;
  }
  return d;
}

export function MindMap({
  data,
  liens = [],
  onSelect,
  selection,
}: {
  data: MindMapData;
  liens?: LienImplique[];
  /** Appelé au clic sur une tuile → détails affichés par le parent. */
  onSelect?: (noeud: Noeud) => void;
  /** `code` (ou nom) du nœud sélectionné → mis en évidence. */
  selection?: string | null;
}) {
  // Mesure du conteneur.
  const ref = useRef<HTMLDivElement>(null);
  const [cadre, setCadre] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const maj = () =>
      setCadre({ w: el.clientWidth - 32, h: el.clientHeight - 32 }); // - padding p-4
    maj();
    const ro = new ResizeObserver(maj);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // 1) Layout à l'espacement MINIMAL → taille naturelle.
  const nat = layout(data, V_GAP_MIN, H_GAP_MIN);
  const wNat = nat.maxX - nat.minX;

  // 2) Espacement ADAPTATIF : si la place dépasse la taille naturelle, on ÉTIRE
  //    les écarts (jamais les tuiles) pour remplir le cadre. Sinon, planchers.
  //    - vertical : chaque feuille reçoit une part de la hauteur dispo.
  //    - horizontal : chaque niveau reçoit une part de la largeur dispo.
  const branchesData = Array.isArray(data.branches) ? data.branches : [];
  const nbFeuilles = Math.max(
    branchesData.filter((_, i) => i % 2 === 0).reduce((s, b) => s + nbFeuillesDe(b), 0),
    branchesData.filter((_, i) => i % 2 === 1).reduce((s, b) => s + nbFeuillesDe(b), 0),
    1,
  );
  const prof = profondeur(branchesData);
  let vGap = V_GAP_MIN;
  let hGap = H_GAP_MIN;
  if (cadre.h > 0 && cadre.h > nat.H) {
    vGap = V_GAP_MIN + (cadre.h - nat.H) / nbFeuilles;
  }
  if (cadre.w > 0 && cadre.w > wNat && prof > 0) {
    hGap = H_GAP_MIN + (cadre.w - wNat) / (prof * 2); // prof niveaux × 2 côtés
  }

  const { places, H, CX, CY, minX, maxX, rCentre } =
    vGap === V_GAP_MIN && hGap === H_GAP_MIN ? nat : layout(data, vGap, hGap);

  // Le SVG est rendu à sa taille réelle (px) : pas de mise à l'échelle des tuiles.
  const svgW = maxX - minX;
  const svgH = H;
  const parCode = new Map(places.filter((p) => p.noeud.code).map((p) => [p.noeud.code!, p]));

  const idNoeud = (n: Noeud) => n.code ?? n.nom;

  const pill = (p: Place) => {
    // Une feature problématique force le rouge (prime sur le type).
    const probleme = estProbleme(p.noeud);
    const t = probleme
      ? TRI_PROBLEME
      : p.noeud.type
        ? TYPES[p.noeud.type] ?? TYPE_DEFAUT
        : null;
    const fill = t ? t.fill : "var(--color-surface)";
    const stroke = t ? t.fill : p.couleur;
    const texte = t ? t.texte : p.couleur;
    const actif = selection != null && idNoeud(p.noeud) === selection;
    // Logo résolu depuis le nom/chemin (1er candidat ; `icone` sert de repli).
    const logoSrc = cheminsLogo(p.noeud.logo)[0] ?? null;
    const aVisuel = Boolean(logoSrc || p.noeud.icone);
    // Décale le texte à droite quand il y a une icône, pour ne pas la chevaucher.
    const xTexte = aVisuel ? p.cx + ICONE_W / 2 : p.cx;
    const xVisuel = p.cx - p.w / 2 + PAD_X;
    const lignes = lignesPill(p.noeud);
    const hPill = hauteurPill(p.noeud);
    const contenuTip = (
      <div className="space-y-1">
        <p className="font-semibold text-fg">{p.noeud.nom}</p>
        {p.noeud.type && <p className="text-muted">{p.noeud.type}</p>}
        {p.noeud.description && <p className="text-fg">{p.noeud.description}</p>}
      </div>
    );
    return (
      <TooltipRiche key={`${p.cx},${p.cy}`} contenu={contenuTip}>
        <g
          onClick={() => onSelect?.(p.noeud)}
          style={{ cursor: onSelect ? "pointer" : "default" }}
        >
        <rect
          x={p.cx - p.w / 2}
          y={p.cy - hPill / 2}
          width={p.w}
          height={hPill}
          rx={Math.min(hPill, H_LIGNE + V_PILL) / 2}
          fill={fill}
          stroke={actif ? "#fff" : stroke}
          strokeWidth={actif ? 3 : t ? 0 : 2}
        />
        {logoSrc ? (
          <image
            href={logoSrc}
            x={xVisuel - 2}
            y={p.cy - 9}
            width={18}
            height={18}
            preserveAspectRatio="xMidYMid meet"
          />
        ) : p.noeud.icone ? (
          <text
            x={xVisuel + 7}
            y={p.cy}
            textAnchor="middle"
            dominantBaseline="central"
            style={{ fontSize: 14 }}
          >
            {p.noeud.icone}
          </text>
        ) : null}
        <text
          x={xTexte}
          y={p.cy}
          textAnchor="middle"
          dominantBaseline="central"
          style={{ fontSize: FS_PILL, fontWeight: 600, fill: texte }}
        >
          {lignes.map((ligne, i) => (
            <tspan
              key={i}
              x={xTexte}
              dy={i === 0 ? -((lignes.length - 1) * H_LIGNE) / 2 : H_LIGNE}
            >
              {ligne}
            </tspan>
          ))}
        </text>
        </g>
      </TooltipRiche>
    );
  };

  return (
    <div
      ref={ref}
      className="min-h-[50vh] w-full overflow-auto rounded-lg border border-bord bg-surface2 p-4"
    >
      <svg
        viewBox={`${minX} 0 ${svgW} ${svgH}`}
        className="mx-auto block"
        width={svgW}
        height={svgH}
      >
        {/* Liens hiérarchiques : du bord externe du parent (ou du cercle) au
            bord interne de l'enfant. */}
        {places.map((p) => {
          const versDroite = p.cx > (p.parent?.cx ?? CX);
          const x2 = p.cx + (versDroite ? -p.w / 2 : p.w / 2); // bord interne enfant
          let x1: number;
          let y1: number;
          if (p.parent) {
            x1 = p.parent.cx + (versDroite ? p.parent.w / 2 : -p.parent.w / 2); // bord externe parent
            y1 = p.parent.cy;
          } else {
            x1 = versDroite ? rCentre : -rCentre; // bord du cercle central
            y1 = CY;
          }
          // Plus la tuile s'éloigne du centre, plus le trait vers son parent est
          // fin (comme des branches qui s'affinent vers les feuilles).
          const epaisseur = Math.max(1, 10 - niveauDe(p) * 1.4);
          return (
            <path
              key={`h-${p.cx},${p.cy}`}
              d={courbe(x1, y1, x2, p.cy)}
              fill="none"
              stroke={p.couleur}
              strokeWidth={epaisseur}
              opacity={0.75}
            />
          );
        })}

        {/* Liens transverses « implique » (pointillés) : ancrés aux extrémités
            LATÉRALES des tuiles, comme les liens hiérarchiques (bord facing). */}
        {liens.map((l, i) => {
          const a = parCode.get(l.de);
          const b = parCode.get(l.vers);
          if (!a || !b) return null;
          // Chaque lien part du bord de la tuile tourné vers l'autre.
          const aDroite = b.cx >= a.cx;
          const x1 = a.cx + (aDroite ? a.w / 2 : -a.w / 2);
          const x2 = b.cx + (aDroite ? -b.w / 2 : b.w / 2);
          return (
            <path
              key={`t-${i}`}
              d={courbe(x1, a.cy, x2, b.cy)}
              fill="none"
              stroke="currentColor"
              strokeWidth={1.5}
              strokeDasharray="4 4"
              className="text-muted"
              opacity={0.8}
            />
          );
        })}

        {/* Nœud central = cercle, rayon ajusté au titre (plancher R_CENTRE_MIN). */}
        <circle cx={CX} cy={CY} r={rCentre} fill="#1e293b" />
        <text
          x={CX}
          y={CY}
          textAnchor="middle"
          dominantBaseline="central"
          style={{ fontSize: FS_CENTRE, fontWeight: 700, fill: "#fff" }}
        >
          {decouper(data.centre, CENTRE_MAX_CAR).map((ligne, i, arr) => (
            <tspan
              key={i}
              x={CX}
              dy={i === 0 ? -((arr.length - 1) * (FS_CENTRE + 4)) / 2 : FS_CENTRE + 4}
            >
              {ligne}
            </tspan>
          ))}
        </text>

        {places.map(pill)}
      </svg>
    </div>
  );
}

function decouper(texte: string, max: number): string[] {
  const src = typeof texte === "string" ? texte : "";
  const mots = src.split(" ");
  const lignes: string[] = [];
  let courant = "";
  for (const mot of mots) {
    if ((courant + " " + mot).trim().length > max) {
      if (courant) lignes.push(courant.trim());
      courant = mot;
    } else courant = (courant + " " + mot).trim();
  }
  if (courant) lignes.push(courant);
  return lignes.length ? lignes : [src];
}

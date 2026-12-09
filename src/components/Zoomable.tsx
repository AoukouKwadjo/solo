import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { Maximize2, Minimize2, Minus, Plus } from "lucide-react";

import { surMachine, useCompact } from "../lib/mode-client";

// Zoomer une figure, et la voir en plein écran.
//
// ## Un zoom implicite
//
// Rien n'est affiché en permanence : on zoome par le geste — Ctrl (ou ⌘) +
// molette, pincement du pavé tactile ou à deux doigts. Les commandes − / % / +
// apparaissent alors **deux secondes** en bas de la figure, le temps de
// corriger ou de revenir à 100 %, puis s'effacent (elles restent tant que le
// pointeur est dessus).
//
// Seul le **plein écran** est toujours là, logé dans le coin bas-droit du
// cadre : la figure prend toute la fenêtre, et Échap ou le même bouton la rend.
//
// ## Pourquoi `transform: scale` et un « gabarit » mesuré
//
// `scale` ne change pas la mise en page : un diagramme agrandi déborderait sans
// que la zone défile. On pose donc autour un gabarit dont la taille est celle
// du contenu × le facteur, mesurée par `ResizeObserver` (que le `transform`
// n'affecte pas). À 100 %, rien de tout ça : le contenu garde exactement sa
// mise en page d'origine (`h-full` compris). La structure, elle, ne change
// jamais — ni d'un facteur à l'autre, ni en plein écran — sinon la figure
// serait remontée et perdrait son nœud sélectionné.
//
// ## Zoomer autour du geste
//
// Le point sous le pointeur (molette) ou entre les deux doigts (pincement)
// reste sous le pointeur : on corrige le défilement juste après le changement
// de facteur. Sans ça, `transform-origin: 0 0` emmènerait tout vers le coin
// haut-gauche, et l'on perdrait de vue ce qu'on voulait agrandir. Les boutons
// zooment autour du centre de la zone visible.
//
// ## Un seul zoom par figure
//
// Une page de diagramme (`PageDiagramme`) est zoomable ; les figures qu'elle
// contient (`RenduElement`) le seraient aussi. À l'intérieur d'un `Zoomable`,
// un autre `Zoomable` ne fait que rendre ses enfants.

const DejaZoomable = createContext(false);

const MIN = 0.25;
const MAX = 4;
const PAS = 1.25;
const VISIBLE_MS = 2000;
const borner = (z: number) => Math.min(MAX, Math.max(MIN, Math.round(z * 100) / 100));

/** Un point de la zone visible (relatif à son coin), à garder fixe. */
type Point = { x: number; y: number };

interface Props {
  children: ReactNode;
  /** La zone prend toute la hauteur de son parent (page de diagramme) ; sinon
   *  elle prend la hauteur de son contenu (figure dans une fiche). */
  plein?: boolean;
  className?: string;
}

export function Zoomable({ children, plein = false, className = "" }: Props) {
  if (useContext(DejaZoomable)) return <>{children}</>;
  return (
    <ZoneZoom plein={plein} className={className}>
      {children}
    </ZoneZoom>
  );
}

function ZoneZoom({
  children,
  plein,
  className,
}: Required<Omit<Props, "children">> & { children: ReactNode }) {
  const compact = useCompact();
  const [z, setZ] = useState(1);
  const [ecran, setEcran] = useState(false);
  const [commandes, setCommandes] = useState(false);
  // Le pincement part du facteur courant, lu sans réabonner les écouteurs.
  const zRef = useRef(z);
  zRef.current = z;
  const defileur = useRef<HTMLDivElement>(null);
  const interieur = useRef<HTMLDivElement>(null);
  // Taille de la zone visible, et taille naturelle du contenu (à 100 %).
  const [zone, setZone] = useState({ l: 0, h: 0 });
  const [nature, setNature] = useState({ l: 0, h: 0 });

  useLayoutEffect(() => {
    const d = defileur.current;
    const i = interieur.current;
    if (!d || !i) return;
    const ro = new ResizeObserver(() => {
      setZone({ l: d.clientWidth, h: d.clientHeight });
      setNature({ l: i.offsetWidth, h: i.offsetHeight });
    });
    ro.observe(d);
    ro.observe(i);
    return () => ro.disconnect();
  }, []);

  // Les commandes : montrées à chaque zoom, effacées 2 s après le dernier —
  // sauf si le pointeur est dessus.
  const minuteur = useRef<number | undefined>(undefined);
  const survolees = useRef(false);
  const montrer = useCallback(() => {
    setCommandes(true);
    window.clearTimeout(minuteur.current);
    minuteur.current = window.setTimeout(() => {
      if (!survolees.current) setCommandes(false);
    }, VISIBLE_MS);
  }, []);
  useEffect(() => () => window.clearTimeout(minuteur.current), []);

  // Le point à garder fixe, et sa position dans le contenu AVANT le zoom
  // (en pixels à 100 %). Appliqué une fois le nouveau facteur posé.
  const ancre = useRef<{ vue: Point; contenu: Point } | null>(null);

  const zoomer = useCallback(
    (f: (z: number) => number, point?: Point) => {
      const d = defileur.current;
      if (d) {
        const vue = point ?? { x: d.clientWidth / 2, y: d.clientHeight / 2 };
        const z0 = zRef.current;
        ancre.current = {
          vue,
          contenu: { x: (d.scrollLeft + vue.x) / z0, y: (d.scrollTop + vue.y) / z0 },
        };
      }
      setZ((z) => borner(f(z)));
      montrer();
    },
    [montrer],
  );

  useLayoutEffect(() => {
    const d = defileur.current;
    const a = ancre.current;
    if (!d || !a) return;
    ancre.current = null;
    d.scrollLeft = a.contenu.x * z - a.vue.x;
    d.scrollTop = a.contenu.y * z - a.vue.y;
  }, [z]);

  // Ctrl/⌘ + molette (et le pincement d'un pavé tactile, que le navigateur
  // traduit ainsi) : l'écouteur doit être non passif pour empêcher le
  // navigateur de zoomer toute la page à la place.
  useEffect(() => {
    const d = defileur.current;
    if (!d) return;
    const surMolette = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      const r = d.getBoundingClientRect();
      zoomer((z) => (e.deltaY < 0 ? z * 1.1 : z / 1.1), {
        x: e.clientX - r.left,
        y: e.clientY - r.top,
      });
    };
    d.addEventListener("wheel", surMolette, { passive: false });
    return () => d.removeEventListener("wheel", surMolette);
  }, [zoomer]);

  // Pincement à deux doigts. `touch-action: pan-x pan-y` (posé sur la zone)
  // retire au navigateur son propre pincement ici : pas besoin d'annuler
  // l'événement, les écouteurs restent passifs.
  useEffect(() => {
    const d = defileur.current;
    if (!d) return;
    let depart: { ecart: number; z: number } | null = null;
    const ecart = (t: TouchList) =>
      Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY);
    const debut = (e: TouchEvent) => {
      if (e.touches.length === 2) depart = { ecart: ecart(e.touches), z: zRef.current };
    };
    const geste = (e: TouchEvent) => {
      if (depart && e.touches.length === 2) {
        const d0 = depart;
        const r = d.getBoundingClientRect();
        zoomer(() => d0.z * (ecart(e.touches) / d0.ecart), {
          x: (e.touches[0].clientX + e.touches[1].clientX) / 2 - r.left,
          y: (e.touches[0].clientY + e.touches[1].clientY) / 2 - r.top,
        });
      }
    };
    const fin = (e: TouchEvent) => {
      if (e.touches.length < 2) depart = null;
    };
    d.addEventListener("touchstart", debut, { passive: true });
    d.addEventListener("touchmove", geste, { passive: true });
    d.addEventListener("touchend", fin, { passive: true });
    return () => {
      d.removeEventListener("touchstart", debut);
      d.removeEventListener("touchmove", geste);
      d.removeEventListener("touchend", fin);
    };
  }, [zoomer]);

  // Échap rend la figure à sa place.
  useEffect(() => {
    if (!ecran) return;
    const surTouche = (e: KeyboardEvent) => e.key === "Escape" && setEcran(false);
    window.addEventListener("keydown", surTouche);
    return () => window.removeEventListener("keydown", surTouche);
  }, [ecran]);

  // En plein écran, une figure de fiche s'étire comme une page de diagramme.
  const etire = plein || ecran;
  const agrandi = z !== 1;
  // À 100 % : la mise en page d'origine. Sinon : contenu à sa taille naturelle
  // (au moins la zone), mis à l'échelle, dans un gabarit qui fait défiler.
  const gabarit: CSSProperties = agrandi
    ? { width: nature.l * z, height: nature.h * z, overflow: "hidden" }
    : { width: "100%", height: etire ? "100%" : undefined };
  const contenu: CSSProperties = agrandi
    ? {
        width: "max-content",
        minWidth: zone.l,
        minHeight: etire ? zone.h : undefined,
        transform: `scale(${z})`,
        transformOrigin: "0 0",
      }
    : { width: "100%", height: etire ? "100%" : undefined };

  // Le coin du plein écran : bas-droit du cadre. Sauf pour une page de
  // diagramme du client mobile, dont le coin bas-droit est sous le bouton
  // flottant des modules : il passe alors en bas à gauche.
  const coinGauche = plein && !ecran && compact;

  return (
    <div
      className={`group/zoom ${
        ecran
          ? "fixed inset-0 z-[70] bg-surface p-3 pt-[max(0.75rem,env(safe-area-inset-top))] pb-[max(0.75rem,env(safe-area-inset-bottom))]"
          : `relative ${plein ? "h-full" : ""} ${className}`
      }`}
    >
      <div
        ref={defileur}
        className={`defilant overflow-auto [touch-action:pan-x_pan-y] ${etire ? "h-full" : ""}`}
      >
        <div style={gabarit}>
          <div ref={interieur} style={contenu}>
            <DejaZoomable.Provider value>{children}</DejaZoomable.Provider>
          </div>
        </div>
      </div>

      {/* Les commandes de zoom : deux secondes, en bas au centre. */}
      <div
        aria-hidden={!commandes}
        onMouseEnter={() => {
          survolees.current = true;
        }}
        onMouseLeave={() => {
          survolees.current = false;
          montrer();
        }}
        onMouseDown={(e) => e.stopPropagation()}
        className={`arrondi absolute bottom-3 left-1/2 z-10 flex -translate-x-1/2 items-center gap-0.5 rounded-full border border-bord bg-surface/95 p-0.5 text-fg shadow-lg backdrop-blur transition-opacity duration-300 ${
          commandes ? "opacity-100" : "pointer-events-none opacity-0"
        }`}
      >
        <BoutonZoom titre="Réduire" onClick={() => zoomer((z) => z / PAS)} desactive={z <= MIN}>
          <Minus className="h-3.5 w-3.5" />
        </BoutonZoom>
        <button
          type="button"
          onClick={() => zoomer(() => 1)}
          title="Taille réelle"
          tabIndex={commandes ? 0 : -1}
          className="arrondi min-w-12 rounded-full px-1 text-xs font-medium tabular-nums hover:bg-fg/10"
        >
          {Math.round(z * 100)} %
        </button>
        <BoutonZoom titre="Agrandir" onClick={() => zoomer((z) => z * PAS)} desactive={z >= MAX}>
          <Plus className="h-3.5 w-3.5" />
        </BoutonZoom>
      </div>

      {/* Le plein écran, toujours là, logé dans le coin du cadre : un onglet
          dont seul le coin intérieur est arrondi. */}
      <button
        type="button"
        onClick={() => setEcran((v) => !v)}
        onMouseDown={(e) => e.stopPropagation()}
        aria-label={ecran ? "Quitter le plein écran" : "Plein écran"}
        // L'infobulle enseigne aussi le zoom, qui n'a pas de bouton à lui.
        title={
          ecran
            ? "Quitter le plein écran (Échap)"
            : surMachine()
              ? "Plein écran — Ctrl + molette pour zoomer"
              : "Plein écran — pincer pour zoomer"
        }
        className={`arrondi absolute bottom-0 z-10 flex h-8 w-8 items-center justify-center border-bord bg-surface2 text-muted transition hover:bg-fg/10 hover:text-fg ${
          coinGauche ? "left-0 rounded-tr-xl border-t border-r" : "right-0 rounded-tl-xl border-t border-l"
        } ${ecran ? "m-3" : ""}`}
      >
        {ecran ? <Minimize2 className="h-4 w-4" /> : <Maximize2 className="h-4 w-4" />}
      </button>
    </div>
  );
}

function BoutonZoom({
  titre,
  onClick,
  desactive = false,
  children,
}: {
  titre: string;
  onClick: () => void;
  desactive?: boolean;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={desactive}
      aria-label={titre}
      title={titre}
      className="arrondi flex h-8 w-8 items-center justify-center rounded-full hover:bg-fg/10 disabled:opacity-30"
    >
      {children}
    </button>
  );
}

import { useId, useState } from "react";
import {
  ChevronRight,
  Database,
  File,
  FileCode,
  FileCog,
  FileJson,
  FileText,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  type LucideIcon,
} from "lucide-react";

import { Markdown } from "../../../components/Markdown";
import { DetailPanel, TooltipRiche } from "../../../components/ui";
import { useDetailDiagramme } from "../../../components/detail-diagramme";
import { runnerApi } from "../../../lib/bridge-api";
import { surMachine } from "../../../lib/mode-client";
import { useNotificationsStore } from "../../../stores/notifications";

/** Ouvre une adresse ou un chemin. Le bureau confie tout à l'agent (navigateur
 *  ou explorateur de la machine). Le mobile ouvre une adresse web dans son
 *  propre navigateur, et propose à la machine d'ouvrir un chemin. */
function ouvrir(cible: string): Promise<void> {
  if (surMachine() || !/^https?:\/\//i.test(cible)) {
    return runnerApi.ouvrirChemin(cible, { action: `Ouvrir ${cible}` });
  }
  window.open(cible, "_blank", "noopener");
  return Promise.resolve();
}

// Helpers de lecture des props (la « customisation depuis la connaissance »).
type P = Record<string, unknown>;
const s = (v: unknown, d = ""): string =>
  typeof v === "string" ? v : typeof v === "number" ? String(v) : d;
const bool = (v: unknown): boolean => v === true || v === "true";

function CtaBouton({ cta }: { cta: P }) {
  const notifier = useNotificationsStore((st) => st.notifier);
  const cible = s(cta.cible) || s(cta.url);
  return (
    <button
      type="button"
      onClick={() => ouvrir(cible).catch((e) => notifier(String(e), "erreur"))}
      className="mt-2 rounded-md bg-indigo-500 px-3 py-1.5 text-sm font-medium text-white transition hover:bg-indigo-400"
    >
      {s(cta.label, "Ouvrir")}
    </button>
  );
}

/** Carte générique : icône, titre, description, fond/bordure, CTA. */
export function Card({ props, corps }: { props: P; corps: string }) {
  const cta = props.cta as P | undefined;
  return (
    <div
      className="rounded-xl border p-4 shadow-sm"
      style={{
        background: s(props.fond) || undefined,
        borderColor: s(props.bordure) || "var(--c-bord)",
      }}
    >
      <div className="flex items-start gap-3">
        {Boolean(props.icone) && (
          <span className="text-2xl" style={{ color: s(props.couleur) || undefined }}>
            {s(props.icone)}
          </span>
        )}
        <div className="min-w-0 flex-1">
          {Boolean(props.titre) && (
            <h4 className="font-semibold text-fg">{s(props.titre)}</h4>
          )}
          {Boolean(props.description) && (
            <p className="text-sm text-muted">{s(props.description)}</p>
          )}
          {corps && (
            <div className="mt-1">
              <Markdown>{corps}</Markdown>
            </div>
          )}
          {cta && <CtaBouton cta={cta} />}
        </div>
      </div>
    </div>
  );
}

/** Badge entièrement stylable depuis les props. */
export function Badge({ props }: { props: P }) {
  return (
    <span
      className="inline-flex items-center rounded-full border px-2.5 py-0.5 text-xs font-medium"
      style={{
        color: s(props.couleurTexte) || "var(--c-fg)",
        background: s(props.couleurFond) || undefined,
        borderColor: s(props.couleurBordure) || "transparent",
        boxShadow: bool(props.shadow) ? "0 1px 4px rgba(0,0,0,0.25)" : undefined,
      }}
    >
      {s(props.texte) || s(props.label)}
    </span>
  );
}

/** CTA externe (ouvrir / télécharger) en card + bouton. */
export function LienCta({ props }: { props: P }) {
  const notifier = useNotificationsStore((st) => st.notifier);
  const url = s(props.url) || s(props.cible);
  const telecharger = s(props.action) === "telecharger";
  return (
    <div className="flex items-center justify-between rounded-xl border border-bord bg-surface2 p-4">
      <div className="flex min-w-0 items-center gap-3">
        {Boolean(props.icone) && (
          <span className="text-xl">{s(props.icone)}</span>
        )}
        <div className="min-w-0">
          <div className="truncate font-medium text-fg">
            {s(props.titre) || url}
          </div>
          {Boolean(props.description) && (
            <div className="truncate text-xs text-muted">
              {s(props.description)}
            </div>
          )}
        </div>
      </div>
      <button
        type="button"
        onClick={() => ouvrir(url).catch((e) => notifier(String(e), "erreur"))}
        className="shrink-0 rounded-md bg-indigo-500 px-3 py-1.5 text-sm font-medium text-white transition hover:bg-indigo-400"
      >
        {telecharger ? "⬇ Télécharger" : "↗ Ouvrir"}
      </button>
    </div>
  );
}

/** Onglets : props.onglets = [{ titre, corps(markdown) }]. */
export function Tabs({ props }: { props: P }) {
  const onglets = Array.isArray(props.onglets) ? (props.onglets as P[]) : [];
  const [actif, setActif] = useState(0);
  if (onglets.length === 0) return null;
  const courant = onglets[Math.min(actif, onglets.length - 1)];
  return (
    <div className="rounded-xl border border-bord bg-surface2 p-3">
      <div className="flex gap-1 border-b border-bord">
        {onglets.map((o, i) => (
          <button
            key={i}
            type="button"
            onClick={() => setActif(i)}
            className={`px-3 py-1.5 text-sm transition ${
              i === actif
                ? "border-b-2 border-indigo-400 text-fg"
                : "text-muted hover:text-fg"
            }`}
          >
            {s(o.titre, `Onglet ${i + 1}`)}
          </button>
        ))}
      </div>
      <div className="pt-3">
        <Markdown>{s(courant?.corps)}</Markdown>
      </div>
    </div>
  );
}

/** Tableau à bordures variables : style = bordures | lignes | colonnes | aucune. */
export function Tableau({ props, corps }: { props: P; corps: string }) {
  const style = s(props.style, "lignes");
  const shadow = bool(props.shadow);
  const entetes = Array.isArray(props.entetes) ? props.entetes : null;
  const lignes = Array.isArray(props.lignes)
    ? (props.lignes as unknown[][])
    : null;

  // Repli : pas de données structurées → on rend le markdown du corps.
  if (!entetes || !lignes) {
    return <Markdown>{corps}</Markdown>;
  }

  const cell = (col: number, row: number, nbCols: number, nbRows: number) => {
    const parts = ["px-3 py-2"];
    if (style === "bordures") parts.push("border border-bord");
    if (style === "lignes" && row < nbRows - 1)
      parts.push("border-b border-bord/60");
    if (style === "colonnes" && col < nbCols - 1)
      parts.push("border-r border-bord");
    return parts.join(" ");
  };

  return (
    <div
      className={`overflow-hidden rounded-xl border border-bord ${
        shadow ? "shadow-md" : "shadow-sm"
      }`}
    >
      <table className="w-full border-collapse text-sm text-fg">
        <thead>
          <tr className="border-b border-bord bg-surface2/80">
            {entetes.map((h, i) => (
              <th
                key={i}
                className={`text-left text-[11px] font-semibold tracking-wide text-muted uppercase ${cell(
                  i,
                  lignes.length,
                  entetes.length,
                  lignes.length,
                )}`}
              >
                {s(h)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {lignes.map((r, ri) => (
            <tr
              key={ri}
              className="transition-colors odd:bg-surface2/30 hover:bg-fg/5"
            >
              {r.map((c, ci) => (
                <td
                  key={ci}
                  className={`${cell(ci, ri, entetes.length, lignes.length)} ${
                    ci === 0 ? "font-medium text-fg" : "text-muted"
                  }`}
                >
                  {s(c)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

// Icône selon le 1er token du libellé (le reste peut être un commentaire).
function iconeFichier(nom: string, dossier: boolean): { Icon: LucideIcon; cls: string } {
  const t = nom.trim().split(/\s/)[0].toLowerCase();
  if (dossier || t.endsWith("/")) return { Icon: Folder, cls: "text-amber-500" };
  const ext = t.includes(".") ? (t.split(".").pop() ?? "") : "";
  switch (ext) {
    case "rs":
      return { Icon: FileCode, cls: "text-orange-500" };
    case "ts":
    case "tsx":
    case "js":
    case "jsx":
      return { Icon: FileCode, cls: "text-blue-500" };
    case "json":
      return { Icon: FileJson, cls: "text-yellow-500" };
    case "md":
      return { Icon: FileText, cls: "text-sky-500" };
    case "sql":
      return { Icon: Database, cls: "text-emerald-500" };
    case "css":
      return { Icon: FileCode, cls: "text-pink-500" };
    case "toml":
    case "lock":
    case "yaml":
    case "yml":
      return { Icon: FileCog, cls: "text-zinc-500" };
    case "png":
    case "jpg":
    case "jpeg":
    case "svg":
    case "ico":
    case "webp":
      return { Icon: ImageIcon, cls: "text-violet-500" };
    default:
      return { Icon: File, cls: "text-muted" };
  }
}

function NoeudArbre({ noeud, niveau }: { noeud: P; niveau: number }) {
  const enfants = Array.isArray(noeud.enfants) ? (noeud.enfants as P[]) : [];
  const aEnfants = enfants.length > 0;
  const [ouvert, setOuvert] = useState(niveau < 1); // racine + 1er niveau ouverts
  const { Icon, cls } = iconeFichier(s(noeud.nom), aEnfants);

  return (
    <div>
      <div
        className="flex items-center gap-1 py-0.5 text-sm text-fg"
        style={{ paddingLeft: `${niveau * 16}px` }}
      >
        {aEnfants ? (
          <button
            type="button"
            onClick={() => setOuvert((o) => !o)}
            className="flex min-w-0 items-center gap-1 transition hover:text-fg"
          >
            <ChevronRight
              className={`h-3.5 w-3.5 shrink-0 text-muted transition ${ouvert ? "rotate-90" : ""}`}
            />
            {ouvert ? (
              <FolderOpen className="h-4 w-4 shrink-0 text-amber-500" />
            ) : (
              <Folder className="h-4 w-4 shrink-0 text-amber-500" />
            )}
            <span className="truncate">{s(noeud.nom)}</span>
          </button>
        ) : (
          <span className="flex min-w-0 items-center gap-1 pl-4.5">
            <Icon className={`h-4 w-4 shrink-0 ${cls}`} />
            <span className="truncate">{s(noeud.nom)}</span>
          </span>
        )}
      </div>
      {ouvert &&
        enfants.map((e, i) => <NoeudArbre key={i} noeud={e} niveau={niveau + 1} />)}
    </div>
  );
}

/** Arborescence (dossiers ET fichiers) : props.racine = { nom, enfants:[…] }.
 *  Chaque entrée porte une icône selon son type (extension). */
export function Arborescence({ props }: { props: P }) {
  const racine = props.racine as P | undefined;
  if (!racine) return null;
  return (
    <div className="border border-bord bg-surface2 p-3">
      <NoeudArbre noeud={racine} niveau={0} />
    </div>
  );
}

// Palette des branches de 1er niveau (les « phases » du WBS) : une couleur pleine
// par branche, texte blanc. Les feuilles restent uniformes (accent discret).
const WBS_PALETTE = [
  "bg-orange-400 border-orange-500",
  "bg-amber-400 border-amber-500",
  "bg-pink-400 border-pink-500",
  "bg-lime-500 border-lime-600",
  "bg-rose-500 border-rose-600",
  "bg-sky-500 border-sky-600",
  "bg-violet-500 border-violet-600",
  "bg-teal-500 border-teal-600",
];

/** Boîte d'un nœud WBS. `variante` : `racine` (neutre), `branche` (colorée par
 *  phase, texte blanc), `feuille` (accent uniforme). */
function BoiteWbs({
  noeud,
  variante,
  couleur,
}: {
  noeud: P;
  variante: "racine" | "branche" | "feuille";
  couleur?: string;
}) {
  const icone = s(noeud.icone);
  const desc = s(noeud.description) || s(noeud.detail);
  const cls =
    variante === "racine"
      ? "bg-surface2 border-bord text-fg font-bold"
      : variante === "branche"
        ? `${couleur ?? "bg-sky-500 border-sky-600"} text-white font-semibold`
        : "bg-teal-500/15 border-teal-500/50 text-fg";
  return (
    <div
      className={`w-40 shrink-0 border px-3 py-2 text-center shadow-sm ${cls}`}
    >
      <p className="text-sm leading-tight">
        {icone && <span className="mr-1">{icone}</span>}
        {s(noeud.nom)}
      </p>
      {desc && <p className="mt-0.5 text-xs opacity-80">{desc}</p>}
    </div>
  );
}

/** Nœud WBS. Racine (depth 0) : enfants en **éventail horizontal** (org-chart) +
 *  barre de liaison. Branches (depth ≥ 1) : enfants **empilés verticalement** sur
 *  un rail gauche continu avec des ergots — la structure classique d'un WBS. */
function NoeudWbs({
  noeud,
  depth,
  couleur,
}: {
  noeud: P;
  depth: number;
  couleur?: string;
}) {
  const enfants = Array.isArray(noeud.enfants) ? (noeud.enfants as P[]) : [];
  const n = enfants.length;
  const variante = depth === 0 ? "racine" : depth === 1 ? "branche" : "feuille";

  if (depth === 0) {
    return (
      <div className="flex flex-col items-center">
        <BoiteWbs noeud={noeud} variante="racine" />
        {n > 0 && (
          <div className="flex flex-col items-center">
            {/* tronc : descente de la racine vers le bus */}
            <div className="h-5 w-px bg-bord" />
            <div className="flex items-start">
              {enfants.map((e, i) => (
                <div key={i} className="relative flex flex-col items-center px-3">
                  {/* bus horizontal : demi-segments qui se rejoignent en ligne continue */}
                  <div
                    className={`absolute top-0 h-px bg-bord ${i === 0 ? "left-1/2" : "left-0"} ${
                      i === n - 1 ? "right-1/2" : "right-0"
                    }`}
                  />
                  {/* descente du bus vers la branche */}
                  <div className="h-5 w-px bg-bord" />
                  <NoeudWbs
                    noeud={e}
                    depth={1}
                    couleur={WBS_PALETTE[i % WBS_PALETTE.length]}
                  />
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    );
  }

  // depth ≥ 1 : boîte puis enfants empilés verticalement sur un rail gauche.
  return (
    <div className="flex flex-col items-start">
      <BoiteWbs noeud={noeud} variante={variante} couleur={couleur} />
      {n > 0 && (
        <div className="relative flex flex-col pl-5">
          {enfants.map((e, i) => {
            const dernier = i === n - 1;
            return (
              <div key={i} className="relative flex items-center py-1.5">
                {/* rail vertical : pleine hauteur, sauf le dernier (s'arrête à l'ergot) */}
                <div
                  className={`absolute left-0 w-px bg-bord ${
                    dernier ? "top-0 h-1/2" : "top-0 bottom-0"
                  }`}
                />
                {/* ergot horizontal du rail vers la boîte */}
                <div className="absolute top-1/2 left-0 h-px w-5 bg-bord" />
                <NoeudWbs noeud={e} depth={depth + 1} />
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

/** Diagramme **WBS** (Work Breakdown Structure) : racine neutre en haut, phases
 *  colorées en éventail, tâches empilées sous chaque phase. Centré, défile si plus
 *  large que le conteneur. */
export function Sitemap({ props }: { props: P }) {
  const racine = props.racine as P | undefined;
  if (!racine) return null;
  return (
    <div className="overflow-auto border border-bord bg-surface p-4">
      <div className="mx-auto w-max">
        <NoeudWbs noeud={racine} depth={0} />
      </div>
    </div>
  );
}

interface TNoeud {
  nom: string;
  valeur: number;
  couleur: string;
  icone: string;
  /** Phrase courte « ce qui ne va pas », affichée sur la tuile (sinon dérivée de description). */
  resume: string;
  description: string;
  severite: string;
  recommandation: string;
  items: string[];
  /** Trace / données brutes (traceback, logs, sortie) affichées en bloc de code. */
  trace: string;
  enfants: TNoeud[];
}

/** Texte court pour la tuile : `resume` sinon `description` débarrassée du markdown. */
function texteCourt(n: TNoeud): string {
  return (n.resume || n.description)
    .replace(/[*_`#>]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

// Sévérité → couleur + libellé (sert la teinte de tuile et le badge).
const SEV: Record<string, { fond: string; texte: string; label: string }> = {
  critique: { fond: "#dc2626", texte: "#fff", label: "Critique" },
  eleve: { fond: "#ea580c", texte: "#fff", label: "Élevé" },
  moyen: { fond: "#d97706", texte: "#fff", label: "Moyen" },
  faible: { fond: "#16a34a", texte: "#fff", label: "Faible" },
  info: { fond: "#6366f1", texte: "#fff", label: "Info" },
};

function parseTNoeud(v: unknown): TNoeud {
  const o = (v ?? {}) as Record<string, unknown>;
  const items = Array.isArray(o.items) ? o.items.map((x) => s(x)).filter(Boolean) : [];
  return {
    nom: s(o.nom),
    valeur: typeof o.valeur === "number" ? o.valeur : 0,
    couleur: s(o.couleur),
    icone: s(o.icone),
    resume: s(o.resume),
    description: s(o.description),
    severite: s(o.severite).toLowerCase(),
    recommandation: s(o.recommandation),
    items,
    trace: s(o.trace),
    enfants: Array.isArray(o.enfants) ? o.enfants.map(parseTNoeud) : [],
  };
}

function totalTreemap(n: TNoeud): number {
  return n.enfants.length
    ? n.enfants.reduce((a, c) => a + totalTreemap(c), 0)
    : Math.max(n.valeur, 1);
}

function fondNoeud(n: TNoeud): string {
  return n.couleur || SEV[n.severite]?.fond || "#6366f1";
}

/** Identifiant d'une tuile : son nom suffit à la distinguer dans un treemap. */
function idTNoeud(n: TNoeud | null): string | null {
  return n ? n.nom : null;
}

interface CtxTreemap {
  /** Identifiant de la tuile ouverte (d'où qu'elle soit montrée). */
  ouvert: string | null;
  onSelect: (n: TNoeud) => void;
}

/** Cellule d'un treemap : surface ∝ valeur (slice-and-dice). Feuille = tuile
 *  formatée (icône + nom + valeur + badge de sévérité), cliquable → détail. */
function CelluleTreemap({
  noeud,
  horizontal,
  ctx,
}: {
  noeud: TNoeud;
  horizontal: boolean;
  ctx: CtxTreemap;
}) {
  if (noeud.enfants.length === 0) {
    const sev = SEV[noeud.severite];
    const actif = ctx.ouvert === idTNoeud(noeud);
    const court = texteCourt(noeud);
    return (
      <TooltipRiche
        contenu={
          <div className="space-y-1">
            <p className="flex items-center gap-1.5 font-semibold text-fg">
              {noeud.icone && <span className="text-base leading-none">{noeud.icone}</span>}
              {noeud.nom}
            </p>
            {sev && <p className="text-muted">{sev.label}</p>}
            {court && <p className="text-fg">{court}</p>}
          </div>
        }
      >
        <button
          type="button"
          onClick={() => ctx.onSelect(noeud)}
          className={`m-px flex min-h-24 min-w-28 flex-col gap-1 overflow-hidden p-2 text-left text-white transition hover:brightness-110 ${
            actif ? "ring-2 ring-white/80 ring-inset" : ""
          }`}
          style={{ flexGrow: totalTreemap(noeud), flexBasis: 0, background: fondNoeud(noeud) }}
        >
          <span className="flex items-start gap-1.5 overflow-hidden">
            {noeud.icone && <span className="shrink-0 text-base leading-none">{noeud.icone}</span>}
            <span className="line-clamp-2 min-w-0 text-sm leading-tight font-semibold">
              {noeud.nom}
            </span>
          </span>
          {/* Problème en clair, d'un coup d'œil (tronqué selon la place). */}
          {court && (
            <span className="line-clamp-4 text-xs leading-snug opacity-95">{court}</span>
          )}
          <span className="mt-auto flex items-center justify-between gap-1 pt-0.5">
            {noeud.valeur > 0 && <span className="text-sm font-bold">{noeud.valeur}</span>}
            {sev && (
              <span className="rounded-sm bg-black/25 px-1.5 py-0.5 text-[10px] font-semibold tracking-wide uppercase">
                {sev.label}
              </span>
            )}
          </span>
        </button>
      </TooltipRiche>
    );
  }
  return (
    <div
      className={`flex ${horizontal ? "flex-row" : "flex-col"}`}
      style={{ flexGrow: totalTreemap(noeud), flexBasis: 0 }}
    >
      {noeud.enfants.map((e, i) => (
        <CelluleTreemap key={i} noeud={e} horizontal={!horizontal} ctx={ctx} />
      ))}
    </div>
  );
}

/** Panneau de détail d'une tuile sélectionnée : icône, sévérité, valeur,
 *  description (markdown), findings et recommandation — bien formaté. */
/** Contenu du détail d'une tuile (sans cadre : c'est `DetailPanel` qui le fournit). */
function DetailTreemap({ noeud }: { noeud: TNoeud }) {
  const sev = SEV[noeud.severite];
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-2">
        {noeud.icone && <span className="text-lg leading-none">{noeud.icone}</span>}
        {sev && (
          <span
            className="rounded px-1.5 py-0.5 text-[10px] font-semibold tracking-wide uppercase"
            style={{ background: sev.fond, color: sev.texte }}
          >
            {sev.label}
          </span>
        )}
        {noeud.valeur > 0 && (
          <span className="ml-auto rounded bg-fg/10 px-1.5 py-0.5 text-[11px] font-medium text-muted">
            score {noeud.valeur}
          </span>
        )}
      </div>
      {noeud.description && (
        <div className="text-sm text-fg [&_strong]:text-fg">
          <Markdown>{noeud.description}</Markdown>
        </div>
      )}
      {/* Findings : rendus comme une vraie liste markdown (puces/énumérations). */}
      {noeud.items.length > 0 && (
        <div className="text-sm text-fg [&_strong]:text-fg">
          <Markdown>{noeud.items.map((it) => `- ${it}`).join("\n")}</Markdown>
        </div>
      )}
      {/* Trace / données brutes : bloc de code (traceback, logs, sortie…). */}
      {noeud.trace && (
        <div>
          <p className="text-[10px] font-semibold tracking-wide text-muted uppercase">Trace / données</p>
          <pre className="mt-1 max-h-72 overflow-auto bg-fg/5 p-2 text-[11px] leading-snug whitespace-pre text-fg">
            {noeud.trace}
          </pre>
        </div>
      )}
      {noeud.recommandation && (
        <div className="border border-emerald-400/40 bg-emerald-500/10 p-2 text-xs text-emerald-700 [&_strong]:text-emerald-800">
          <span className="font-semibold">Recommandation : </span>
          <Markdown>{noeud.recommandation}</Markdown>
        </div>
      )}
    </div>
  );
}

interface EtapeSwim {
  couloir: string;
  nom: string;
  type: string;
  detail: string;
  description: string;
  statut: string; // "ok" (passé) | "echec" (échoué) | ""
  attendu: string;
  obtenu: string;
  /** Trace / données brutes (traceback, logs) en bloc de code dans le détail. */
  trace: string;
}
interface Couloir {
  nom: string;
  couleur: string;
}

/** Normalise un statut de passage : ok / echec / "". */
function normStatut(v: string): string {
  const x = v.toLowerCase();
  if (/^(ok|pass|passe|passé|succes|succès|vert)/.test(x)) return "ok";
  if (/^(echec|échec|echoue|échoué|fail|ko|rouge)/.test(x)) return "echec";
  return "";
}

const PALETTE_SWIM = [
  "#10b981",
  "#3b82f6",
  "#6366f1",
  "#f59e0b",
  "#ef4444",
  "#8b5cf6",
  "#14b8a6",
  "#ec4899",
];

// Forme + remplissage par type d'étape (BPMN simplifié).
type Forme = "pilule" | "losange" | "rect";
const TYPE_ETAPE: Record<string, { forme: Forme; fill?: string; glyphe?: string }> = {
  debut: { forme: "pilule", fill: "#10b981", glyphe: "▶" },
  fin: { forme: "pilule", fill: "#10b981", glyphe: "✓" },
  erreur: { forme: "pilule", fill: "#ef4444", glyphe: "✕" },
  decision: { forme: "losange", glyphe: "?" },
  test: { forme: "rect", glyphe: "✓" },
  action: { forme: "rect" },
};

function parseEtape(v: unknown): EtapeSwim {
  const o = (v ?? {}) as Record<string, unknown>;
  return {
    couloir: s(o.couloir) || s(o.lane),
    // `nom` est le champ canonique ; on tolère les synonymes que Claude emploie
    // parfois (`titre`, `label`) plutôt que de rejeter silencieusement l'étape.
    nom: s(o.nom) || s(o.titre) || s(o.label),
    type: s(o.type).toLowerCase() || "action",
    detail: s(o.detail),
    description: s(o.description),
    statut: normStatut(s(o.statut)),
    attendu: s(o.attendu),
    obtenu: s(o.obtenu),
    trace: s(o.trace),
  };
}

// Dimensions fixes (px) → positions calculables pour tracer les flèches en SVG.
const LABEL_W = 128;
const COL_W = 176;
const ROW_H = 96;
const NODE_W = 144;
const NODE_H = 56;

function NodeBpmn({ e, laneColor }: { e: EtapeSwim; laneColor: string }) {
  const t = TYPE_ETAPE[e.type] ?? TYPE_ETAPE.action;
  const taille = { width: NODE_W, height: NODE_H } as const;
  if (t.forme === "losange") {
    return (
      <div
        className="flex h-full w-full items-center justify-center p-1 text-center text-white"
        style={{ ...taille, background: laneColor, clipPath: "polygon(50% 0,100% 50%,50% 100%,0 50%)" }}
        title={e.detail || e.nom}
      >
        <span className="line-clamp-2 px-4 text-[10px] leading-tight font-semibold">{e.nom}</span>
      </div>
    );
  }
  if (t.forme === "pilule") {
    return (
      <div
        className="flex items-center justify-center gap-1 p-1 text-center text-white"
        style={{ ...taille, background: t.fill, clipPath: "inset(0 round 9999px)" }}
        title={e.detail || e.nom}
      >
        {t.glyphe && <span className="text-xs leading-none">{t.glyphe}</span>}
        <span className="line-clamp-2 text-[11px] leading-tight font-bold">{e.nom}</span>
      </div>
    );
  }
  return (
    <div
      className="flex flex-col items-center justify-center gap-0.5 border-2 bg-surface p-1 text-center shadow-sm"
      style={{ ...taille, borderColor: laneColor }}
      title={e.detail || e.nom}
    >
      <span className="flex items-center gap-1">
        {t.glyphe && (
          <span className="text-[11px] leading-none" style={{ color: laneColor }}>
            {t.glyphe}
          </span>
        )}
        <span className="line-clamp-2 text-[11px] leading-tight font-semibold text-fg">
          {e.nom}
        </span>
      </span>
      {e.detail && <span className="line-clamp-1 text-[9px] text-muted">{e.detail}</span>}
    </div>
  );
}

/** Diagramme en couloirs (swimlane / BPMN) : `couloirs` (acteurs, string ou
 *  {nom,couleur}) en bandes colorées + `etapes` ordonnées `{couloir,nom,type,
 *  detail}` posées dans leur bande à leur colonne d'ordre, reliées par des
 *  **flèches** (SVG, routage orthogonal, y compris entre couloirs). */
/** Pastille de statut (passé / échoué) — coin du nœud, marquage clair. */
function badgeStatut(statut: string) {
  if (statut === "ok")
    return { txt: "✓", bg: "#10b981", label: "Passé" };
  if (statut === "echec")
    return { txt: "✕", bg: "#ef4444", label: "Échoué" };
  return null;
}

/** Panneau de détail d'une étape sélectionnée (statut clair + description +
 *  attendu/obtenu). */
/** Contenu du détail d'une étape (sans cadre : c'est `DetailPanel` qui le fournit). */
function DetailEtape({ e }: { e: EtapeSwim }) {
  const st = badgeStatut(e.statut);
  return (
    <div className="space-y-2">
      {st && (
        <span
          className="inline-block rounded px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-white uppercase"
          style={{ background: st.bg }}
        >
          {st.txt} {st.label}
        </span>
      )}
      {(e.description || e.detail) && (
        <div className="text-sm text-fg [&_strong]:text-fg">
          <Markdown>{e.description || e.detail}</Markdown>
        </div>
      )}
      {(e.attendu || e.obtenu) && (
        <div className="grid gap-1 text-xs sm:grid-cols-2">
          {e.attendu && (
            <p className="border border-bord bg-surface2 p-2">
              <span className="font-semibold text-fg">Attendu : </span>
              <span className="text-muted">{e.attendu}</span>
            </p>
          )}
          {e.obtenu && (
            <p
              className="border p-2"
              style={{
                borderColor: e.statut === "echec" ? "#ef4444" : "var(--c-bord)",
                background: e.statut === "echec" ? "rgba(239,68,68,0.08)" : "var(--c-surface2)",
              }}
            >
              <span className="font-semibold text-fg">Obtenu : </span>
              <span className={e.statut === "echec" ? "text-rose-600" : "text-muted"}>
                {e.obtenu}
              </span>
            </p>
          )}
        </div>
      )}
      {/* Trace / données brutes (traceback, logs…) en bloc de code. */}
      {e.trace && (
        <div>
          <p className="text-[10px] font-semibold tracking-wide text-muted uppercase">Trace / données</p>
          <pre className="mt-1 max-h-72 overflow-auto bg-fg/5 p-2 text-[11px] leading-snug whitespace-pre text-fg">
            {e.trace}
          </pre>
        </div>
      )}
    </div>
  );
}

export function Swimlane({ props }: { props: P }) {
  const marqueur = useId().replace(/[:]/g, "");
  const [selectionLocale, setSelectionLocale] = useState<EtapeSwim | null>(null);
  // Dans une page de diagramme, le détail part vers le panneau UNIQUE de la
  // page ; hors d'une telle page, ce bloc garde le sien.
  const canal = useDetailDiagramme();
  const titre = s(props.titre);
  const etapes = Array.isArray(props.etapes)
    ? props.etapes.map(parseEtape).filter((e) => e.nom)
    : [];
  // Plutôt que de disparaître en silence (bloc `:::` présent mais props illisibles
  // — souvent un YAML `etapes` mal formé), on affiche un repère explicite : ça
  // dit QUEL bloc est cassé au lieu de laisser un trou inexpliqué dans la page.
  if (etapes.length === 0) {
    return (
      <div className="border border-amber-400/50 bg-amber-500/10 p-3 text-xs text-amber-700 dark:text-amber-300">
        <p className="font-semibold">Swimlane vide ou illisible.</p>
        <p className="mt-1">
          Le bloc <code className="rounded bg-fg/10 px-1">::: swimlane</code> n'a
          pas d'<code className="rounded bg-fg/10 px-1">etapes</code> exploitables
          {Array.isArray(props.etapes)
            ? " (chaque étape doit avoir un `nom`)."
            : " (front-matter YAML manquant ou mal formé — vérifie l'indentation)."}
        </p>
      </div>
    );
  }

  const declares = Array.isArray(props.couloirs) ? (props.couloirs as unknown[]) : [];
  let couloirs: Couloir[] = declares
    .map((c, i) =>
      typeof c === "string"
        ? { nom: c, couleur: PALETTE_SWIM[i % PALETTE_SWIM.length] }
        : {
            nom: s((c as Record<string, unknown>).nom),
            couleur:
              s((c as Record<string, unknown>).couleur) || PALETTE_SWIM[i % PALETTE_SWIM.length],
          },
    )
    .filter((l) => l.nom);
  if (couloirs.length === 0) {
    couloirs = [...new Set(etapes.map((e) => e.couloir).filter(Boolean))].map((n, i) => ({
      nom: n,
      couleur: PALETTE_SWIM[i % PALETTE_SWIM.length],
    }));
  }
  const ligne = (c: string) => Math.max(0, couloirs.findIndex((l) => l.nom === c));

  const N = etapes.length;
  const L = couloirs.length;
  const largeur = LABEL_W + N * COL_W;
  const hauteur = L * ROW_H;

  // Géométrie d'une étape (coords absolues dans le diagramme).
  const cx = (i: number) => LABEL_W + i * COL_W + COL_W / 2;
  const cy = (i: number) => ligne(etapes[i].couloir) * ROW_H + ROW_H / 2;
  const gauche = (i: number) => cx(i) - NODE_W / 2;
  const droite = (i: number) => cx(i) + NODE_W / 2;

  // Identifiant d'une étape, stable pour dire à la page laquelle est ouverte.
  const idEtape = (e: EtapeSwim, i: number) => e.detail || `${e.couloir}/${e.nom}/${i}`;
  const selectionner = (e: EtapeSwim, i: number) => {
    if (canal) {
      canal.montrer({
        id: idEtape(e, i),
        titre: e.nom,
        sousTitre: `${e.couloir} · ${e.type}`,
        contenu: <DetailEtape e={e} />,
      });
      return;
    }
    setSelectionLocale(e);
  };

  return (
    // Sans cadre propre quand la page prend la main : la carte de la page en
    // fournit déjà un, et deux cadres imbriqués font une galerie dans une
    // galerie.
    <div
      className={
        canal
          ? "flex h-full items-start"
          : "flex items-start gap-2 border border-bord bg-surface p-2"
      }
    >
      {/* Panneau local SEULEMENT hors page de diagramme. */}
      {!canal && (
        <DetailPanel
          ouvert={selectionLocale != null}
          onFermer={() => setSelectionLocale(null)}
          titre={selectionLocale ? selectionLocale.nom : ""}
          sousTitre={
            selectionLocale
              ? `${selectionLocale.couloir} · ${selectionLocale.type}`
              : undefined
          }
        >
          {selectionLocale && <DetailEtape e={selectionLocale} />}
        </DetailPanel>
      )}

      <div className="min-w-0 flex-1">
      {titre && (
        <p className="mb-2 px-1 text-xs font-semibold tracking-wide text-fg uppercase">{titre}</p>
      )}
      <div className="overflow-x-auto">
      <div className="relative" style={{ width: largeur, height: hauteur }}>
        {/* Bandes des couloirs + libellés colorés. */}
        {couloirs.map((c, l) => (
          <div key={c.nom} style={{ position: "absolute", top: l * ROW_H, left: 0, width: largeur, height: ROW_H }}>
            <div className="h-full w-full border-b border-bord" style={{ background: `${c.couleur}14` }} />
            <div
              className="absolute top-0 left-0 flex h-full items-center justify-center p-2 text-center text-xs leading-tight font-bold text-white"
              style={{ width: LABEL_W, background: c.couleur }}
            >
              {c.nom}
            </div>
          </div>
        ))}

        {/* Fond pointillé sur la zone des étapes. */}
        <div
          className="pointer-events-none absolute opacity-50"
          style={{
            top: 0,
            left: LABEL_W,
            width: N * COL_W,
            height: hauteur,
            backgroundImage: "radial-gradient(var(--c-bord) 1px, transparent 1px)",
            backgroundSize: "16px 16px",
          }}
        />

        {/* Flèches de flux (routage orthogonal droite → bas/haut → droite). */}
        <svg
          className="pointer-events-none absolute top-0 left-0"
          width={largeur}
          height={hauteur}
        >
          <defs>
            <marker
              id={`fl-${marqueur}`}
              markerWidth="7"
              markerHeight="7"
              refX="6"
              refY="3"
              orient="auto"
            >
              <path d="M0,0 L6,3 L0,6 Z" fill="var(--c-muted)" />
            </marker>
          </defs>
          {etapes.slice(0, -1).map((_, i) => {
            const sx = droite(i);
            const sy = cy(i);
            const ex = gauche(i + 1);
            const ey = cy(i + 1);
            const mx = (sx + ex) / 2;
            return (
              <path
                key={i}
                d={`M ${sx} ${sy} H ${mx} V ${ey} H ${ex}`}
                fill="none"
                stroke="var(--c-muted)"
                strokeWidth={1.5}
                markerEnd={`url(#fl-${marqueur})`}
              />
            );
          })}
        </svg>

        {/* Nœuds (cliquables) + pastille de statut. */}
        {etapes.map((e, i) => {
          const st = badgeStatut(e.statut);
          const actif = canal
            ? canal.courant === idEtape(e, i)
            : selectionLocale === e;
          return (
            <TooltipRiche
              key={i}
              contenu={
                <div className="space-y-1">
                  <p className="font-semibold text-fg">{e.nom}</p>
                  <p className="text-muted">
                    {e.couloir} · {e.type}
                  </p>
                  {(e.description || e.detail) && (
                    <p className="text-fg">{e.description || e.detail}</p>
                  )}
                </div>
              }
            >
              <button
                type="button"
                onClick={() => selectionner(e, i)}
                className="absolute flex items-center justify-center transition hover:brightness-105"
                style={{
                  left: gauche(i),
                  top: cy(i) - NODE_H / 2,
                  width: NODE_W,
                  height: NODE_H,
                  boxShadow: actif ? "0 0 0 2px var(--c-fg)" : undefined,
                }}
              >
                <NodeBpmn e={e} laneColor={couloirs[ligne(e.couloir)].couleur} />
                {st && (
                  <span
                    className="absolute -top-1.5 -right-1.5 flex h-4 w-4 items-center justify-center text-[10px] font-bold text-white"
                    style={{ background: st.bg, clipPath: "inset(0 round 9999px)" }}
                    title={st.label}
                  >
                    {st.txt}
                  </span>
                )}
              </button>
            </TooltipRiche>
          );
        })}
      </div>
      </div>

      {!(canal ? canal.courant : selectionLocale) && (
        <p className="mt-1.5 px-1 text-[11px] text-muted italic">
          Cliquez une étape pour le détail (statut, attendu/obtenu).
        </p>
      )}
      </div>
    </div>
  );
}

/** Treemap : `props.noeuds = [{nom, valeur, couleur, icone, severite,
 *  description, items, recommandation, enfants?}]`. Surface ∝ valeur ; clic sur
 *  une tuile = panneau de détail formaté. */
export function Treemap({ props }: { props: P }) {
  const noeuds = Array.isArray(props.noeuds) ? props.noeuds.map(parseTNoeud) : [];
  const [selectionLocale, setSelectionLocale] = useState<TNoeud | null>(null);
  // Dans une page de diagramme, le détail part vers le panneau UNIQUE de la
  // page ; hors d'une telle page, ce bloc garde le sien.
  const canal = useDetailDiagramme();
  if (noeuds.length === 0) return null;
  const titre = s(props.titre);

  const ouvert = canal ? canal.courant : idTNoeud(selectionLocale);
  const selectionner = (n: TNoeud) => {
    if (canal) {
      canal.montrer({
        id: idTNoeud(n)!,
        titre: n.nom,
        contenu: <DetailTreemap noeud={n} />,
      });
      return;
    }
    setSelectionLocale(n);
  };

  return (
    <div
      className={
        canal
          ? "flex h-full items-start"
          : "flex items-start gap-2 border border-bord bg-surface2 p-2"
      }
    >
      {/* Panneau local SEULEMENT hors page de diagramme. */}
      {!canal && (
        <DetailPanel
          ouvert={selectionLocale != null}
          onFermer={() => setSelectionLocale(null)}
          titre={selectionLocale ? selectionLocale.nom : ""}
        >
          {selectionLocale && <DetailTreemap noeud={selectionLocale} />}
        </DetailPanel>
      )}

      <div className="min-w-0 flex-1">
        {titre && (
          <p className="mb-1.5 px-1 text-xs font-semibold tracking-wide text-fg uppercase">
            {titre}
          </p>
        )}
        <div className="flex h-72 w-full flex-row overflow-hidden">
          {noeuds.map((n, i) => (
            <CelluleTreemap
              key={i}
              noeud={n}
              horizontal={false}
              ctx={{ ouvert, onSelect: selectionner }}
            />
          ))}
        </div>
        {!ouvert && (
          <p className="mt-1.5 px-1 text-[11px] text-muted italic">
            Cliquez une tuile pour le détail.
          </p>
        )}
      </div>
    </div>
  );
}

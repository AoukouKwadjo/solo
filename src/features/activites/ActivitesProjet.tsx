import { useEffect, useMemo, useState } from "react";
import { Badge, Button, Select } from "../../components/ui";
import {
  CalendarDays,
  CalendarRange,
  ChevronLeft,
  ChevronRight,
  GanttChartSquare,
  LayoutGrid,
  Play,
  RefreshCw,
} from "lucide-react";

import { Markdown } from "../../components/Markdown";
import { SurfaceCard } from "../../components/SurfaceCard";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import type { NoeudConnaissance } from "../connaissance/RenduElement";
import { useRevision } from "../../stores/connaissance";

interface Props {
  projetId: number;
}

const s = (v: unknown, d = ""): string => (typeof v === "string" ? v : d);
const n = (v: unknown): number | undefined =>
  typeof v === "number" ? v : undefined;

interface CarteK {
  titre: string;
  description: string;
  points?: number;
  badge: string;
  couleur: string;
}
interface ColonneK {
  titre: string;
  couleur: string;
  cartes: CarteK[];
}

function lireColonnes(kanban?: NoeudConnaissance): ColonneK[] {
  const cols = Array.isArray(kanban?.props.colonnes)
    ? (kanban!.props.colonnes as unknown[])
    : [];
  return cols.map((c) => {
    const o = c as Record<string, unknown>;
    const couleur = s(o.couleur) || "#94a3b8";
    const cartes = Array.isArray(o.cartes) ? o.cartes : [];
    return {
      titre: s(o.titre),
      couleur,
      cartes: cartes.map((ca) => {
        const k = ca as Record<string, unknown>;
        return {
          titre: s(k.titre),
          description: s(k.description),
          points: n(k.points),
          badge: s(k.badge),
          couleur: s(k.couleur) || couleur,
        };
      }),
    };
  });
}

interface Stat {
  label: string;
  valeur: string;
  txt: string;
  bg: string;
}

function lireStats(sprint: NoeudConnaissance | undefined, total: number): Stat[] {
  const p = sprint?.props ?? {};
  const planifies = n(p.engages) ?? n(p.capacite);
  const completes = n(p.completes);
  return [
    {
      label: "Points planifiés",
      valeur: planifies !== undefined ? `${planifies} pts` : "—",
      txt: "text-rose-500",
      bg: "bg-rose-500/10",
    },
    {
      label: "Points complétés",
      valeur: completes !== undefined ? `${completes} pts` : "—",
      txt: "text-emerald-500",
      bg: "bg-emerald-500/10",
    },
    {
      label: "Activités",
      valeur: String(total),
      txt: "text-amber-500",
      bg: "bg-amber-500/10",
    },
    {
      label: "Jours restants",
      valeur: n(p.joursRestants) !== undefined ? String(n(p.joursRestants)) : "—",
      txt: "text-violet-500",
      bg: "bg-violet-500/10",
    },
  ];
}

const JOURS = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"];
const pad2 = (x: number) => String(x).padStart(2, "0");
const isoJour = (a: number, m: number, j: number) => `${a}-${pad2(m + 1)}-${pad2(j)}`;

/** Vue calendrier mensuelle (style agenda) : chaque session `activite/<date>.md`
 *  apparaît comme un événement sur sa date ; cliquer sélectionne cette session. */
function Calendrier({
  evenements,
  couranteCle,
  onSelect,
}: {
  evenements: { cle: string; titre: string }[];
  couranteCle: string;
  onSelect: (cle: string) => void;
}) {
  const base = couranteCle ? new Date(`${couranteCle}T00:00:00`) : new Date();
  const [mois, setMois] = useState(() => new Date(base.getFullYear(), base.getMonth(), 1));
  const annee = mois.getFullYear();
  const m = mois.getMonth();
  const decalage = (new Date(annee, m, 1).getDay() + 6) % 7; // semaine débutant lundi
  const nbJours = new Date(annee, m + 1, 0).getDate();
  const total = Math.ceil((decalage + nbJours) / 7) * 7;
  const cases = Array.from({ length: total }, (_, i) => {
    const jour = i - decalage + 1;
    return jour >= 1 && jour <= nbJours ? jour : null;
  });
  const parDate = new Map(evenements.map((e) => [e.cle, e]));
  const today = new Date();
  const isoToday = isoJour(today.getFullYear(), today.getMonth(), today.getDate());
  const label = mois.toLocaleDateString("fr-FR", { month: "long", year: "numeric" });

  return (
    <div className="p-4">
      <div className="mb-3 flex items-center justify-between">
        <button
          type="button"
          onClick={() => setMois(new Date(annee, m - 1, 1))}
          className="flex h-7 w-7 items-center justify-center rounded transition hover:bg-fg/10"
        >
          <ChevronLeft className="h-4 w-4" />
        </button>
        <span className="text-sm font-semibold text-fg capitalize">{label}</span>
        <button
          type="button"
          onClick={() => setMois(new Date(annee, m + 1, 1))}
          className="flex h-7 w-7 items-center justify-center rounded transition hover:bg-fg/10"
        >
          <ChevronRight className="h-4 w-4" />
        </button>
      </div>
      <div className="grid grid-cols-7 gap-px bg-bord">
        {JOURS.map((j) => (
          <div key={j} className="bg-surface2 py-1 text-center text-[11px] font-semibold text-muted uppercase">
            {j}
          </div>
        ))}
        {cases.map((jour, i) => {
          if (jour === null) return <div key={i} className="min-h-20 bg-surface2/20" />;
          const iso = isoJour(annee, m, jour);
          const ev = parDate.get(iso);
          const estAujourdhui = iso === isoToday;
          const selectionne = iso === couranteCle;
          return (
            <div
              key={i}
              className={`min-h-20 bg-surface p-1 ${selectionne ? "ring-2 ring-emerald-400 ring-inset" : ""}`}
            >
              <div
                className={`text-[11px] ${
                  estAujourdhui
                    ? "inline-flex h-5 w-5 items-center justify-center rounded-full bg-emerald-500 font-semibold text-white"
                    : "text-muted"
                }`}
              >
                {jour}
              </div>
              {ev && (
                <button
                  type="button"
                  onClick={() => onSelect(ev.cle)}
                  title={ev.titre}
                  className="mt-1 block w-full truncate rounded bg-indigo-500/15 px-1 py-0.5 text-left text-[10px] text-indigo-600 transition hover:bg-indigo-500/25"
                >
                  {ev.titre}
                </button>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}

interface TacheGantt {
  nom: string;
  debut: string;
  fin: string;
  couleur: string;
}

/** Vue Gantt : barres horizontales positionnées par dates (bloc `gantt`). */
function GanttVue({ taches }: { taches: TacheGantt[] }) {
  const valides = taches.filter((t) => t.debut && t.fin);
  if (valides.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center gap-2 py-16 text-center">
        <GanttChartSquare className="h-12 w-12 text-muted/50" />
        <p className="text-sm font-medium text-fg">Aucune tâche datée</p>
        <p className="text-xs text-muted">
          Ajoutez un bloc <code className="rounded bg-fg/10 px-1">gantt</code> (taches avec
          debut/fin) dans l'activité.
        </p>
      </div>
    );
  }
  const bornes = valides.flatMap((t) => [Date.parse(t.debut), Date.parse(t.fin)]);
  const min = Math.min(...bornes);
  const max = Math.max(...bornes);
  const span = Math.max(max - min, 86_400_000);
  const iso = (n: number) => new Date(n).toISOString().slice(0, 10);
  return (
    <div className="space-y-2 p-4">
      {valides.map((t, i) => {
        const d = Date.parse(t.debut);
        const f = Date.parse(t.fin);
        const left = ((d - min) / span) * 100;
        const width = Math.max(((f - d) / span) * 100, 2);
        return (
          <div key={i} className="flex items-center gap-3">
            <div className="w-44 shrink-0 truncate text-xs text-fg" title={t.nom}>
              {t.nom}
            </div>
            <div className="relative h-5 flex-1 bg-surface2">
              <div
                className="absolute top-0 h-5"
                style={{ left: `${left}%`, width: `${width}%`, background: t.couleur }}
                title={`${t.debut} → ${t.fin}`}
              />
            </div>
          </div>
        );
      })}
      <div className="flex justify-between pl-44 text-[10px] text-muted">
        <span>{iso(min)}</span>
        <span>{iso(max)}</span>
      </div>
    </div>
  );
}

/** Page Activités : pilotée par les éléments de connaissance `activite/<date>.md`
 *  (une session = un fichier). Un sélecteur choisit la date ; le sprint et le
 *  kanban gardent le design existant, alimentés par la connaissance choisie. */
export function ActivitesProjet({ projetId }: Props) {
  const notifier = useNotificationsStore((st) => st.notifier);
  const [vue, setVue] = useState<"kanban" | "gantt" | "calendrier">("kanban");
  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [date, setDate] = useState<string>("");
  const [sync, setSync] = useState(false);

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  // Activités disponibles (une par fichier), les plus récentes d'abord.
  const activites = useMemo(
    () =>
      construireArbre(elements)
        .filter((node) => node.type_code === "activite")
        .sort((a, b) => (b.cle ?? "").localeCompare(a.cle ?? "")),
    [elements],
  );

  // Sélection courante (par défaut la plus récente).
  const courante = useMemo(
    () => activites.find((a) => a.cle === date) ?? activites[0],
    [activites, date],
  );

  const titre = courante?.enfants.find((e) => e.type_code === "titre")?.corps;
  const analyse = courante?.enfants
    .filter((e) => ["analyse", "narratif"].includes(e.type_code))
    .map((e) => e.corps)
    .filter(Boolean)
    .join("\n\n");
  const sprint = courante?.enfants.find((e) => e.type_code === "sprint");
  const colonnes = useMemo(
    () => lireColonnes(courante?.enfants.find((e) => e.type_code === "kanban")),
    [courante],
  );
  const total = colonnes.reduce((acc, c) => acc + c.cartes.length, 0);
  const progression = n(sprint?.props.progression);

  // Tâches du Gantt (bloc `gantt` de l'activité courante).
  const tachesGantt = useMemo<TacheGantt[]>(() => {
    const g = courante?.enfants.find((e) => e.type_code === "gantt");
    const arr = Array.isArray(g?.props.taches) ? (g!.props.taches as unknown[]) : [];
    return arr.map((x) => {
      const o = x as Record<string, unknown>;
      return {
        nom: s(o.nom),
        debut: s(o.debut),
        fin: s(o.fin),
        couleur: s(o.couleur) || "#6366f1",
      };
    });
  }, [courante]);

  // Événements du calendrier : une session par date (cle), titrée.
  const evenements = useMemo(
    () =>
      activites.map((a) => ({
        cle: a.cle ?? "",
        titre: a.enfants.find((e) => e.type_code === "titre")?.corps || a.cle || "",
      })),
    [activites],
  );

  const synchroniser = () => {
    setSync(true);
    connaissanceApi
      .ingererCategorie(projetId, "activite")
      .then((nb) => {
        notifier(`${nb} activité(s) synchronisée(s).`, "succes");
        return connaissanceApi.lister(projetId);
      })
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setSync(false));
  };

  return (
    <div className="h-full overflow-y-auto bg-surface p-6">
      {/* Entête + sélecteur de date. */}
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="text-2xl font-bold text-fg">Activités</h1>
          {activites.length > 0 && (
            <Select
              sizing="sm"
              value={courante?.cle ?? ""}
              onChange={(e) => setDate(e.target.value)}
            >
              {activites.map((a) => (
                <option key={a.id} value={a.cle ?? ""}>
                  {a.cle ?? "—"}
                </option>
              ))}
            </Select>
          )}
        </div>
        <Button color="light" size="sm" onClick={synchroniser} disabled={sync}>
          <RefreshCw className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
          Synchroniser
        </Button>
      </div>

      {!courante ? (
        <SurfaceCard>
          <div className="flex flex-col items-center justify-center gap-2 py-12 text-center">
            <CalendarDays className="h-10 w-10 text-muted/50" />
            <p className="text-sm font-medium text-fg">Aucune activité</p>
            <p className="text-xs text-muted">
              Renseignez <code className="rounded bg-fg/10 px-1">.solo/activite/&lt;date&gt;.md</code>{" "}
              puis « Synchroniser ».
            </p>
          </div>
        </SurfaceCard>
      ) : (
        <>
          {/* Card sprint (même design), alimentée par la connaissance. */}
          <div className="mb-4 overflow-hidden border border-bord bg-surface2 shadow-sm">
            <div className="h-1.5 w-full bg-blue-500" />
            <div className="flex flex-col gap-4 p-5">
              <div className="flex items-start justify-between gap-3">
                <div className="flex items-center gap-2.5">
                  <span className="flex h-9 w-9 items-center justify-center bg-linear-to-br from-blue-500 to-indigo-600 text-white shadow-sm">
                    <Play className="h-4 w-4" />
                  </span>
                  <div>
                    <h2 className="text-base font-semibold text-fg">
                      {titre || s(sprint?.props.nom) || "Sprint"}
                    </h2>
                    <p className="mt-0.5 inline-flex items-center gap-1.5 text-xs text-muted">
                      <CalendarDays className="h-3.5 w-3.5" />
                      {courante.cle}
                    </p>
                  </div>
                </div>
                {Boolean(sprint?.props.statut) && (
                  <Badge color="info" className="inline-flex items-center gap-1">
                    <span className="h-1.5 w-1.5 rounded-full bg-blue-500" />
                    {s(sprint?.props.statut)}
                  </Badge>
                )}
              </div>

              <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
                {lireStats(sprint, total).map((st) => (
                  <div key={st.label} className={`p-3 ${st.bg}`}>
                    <p className="text-[11px] font-medium text-muted">{st.label}</p>
                    <p className={`text-xl font-bold ${st.txt}`}>{st.valeur}</p>
                  </div>
                ))}
              </div>

              {progression !== undefined && (
                <div>
                  <div className="mb-1 flex items-center justify-between text-xs text-muted">
                    <span>Progression sprint</span>
                    <span className="font-semibold text-fg">{progression}%</span>
                  </div>
                  <div className="h-1.5 w-full bg-fg/10">
                    <div
                      className="h-1.5 bg-blue-500"
                      style={{ width: `${Math.min(Math.max(progression, 0), 100)}%` }}
                    />
                  </div>
                </div>
              )}

              {analyse && (
                <div>
                  <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                    Ce qui a été fait
                  </p>
                  <div className="text-sm text-fg [&_strong]:font-semibold">
                    <Markdown>{analyse}</Markdown>
                  </div>
                </div>
              )}
            </div>
          </div>

          {/* Kanban (même design), colonnes issues de la connaissance. */}
          <SurfaceCard padding="p-0" gap="gap-0">
            <div className="flex flex-wrap items-center gap-3 border-b border-bord px-4 py-3">
              <div className="flex overflow-hidden border border-bord">
                <button
                  type="button"
                  onClick={() => setVue("kanban")}
                  className={`flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium ${
                    vue === "kanban" ? "bg-emerald-600 text-white" : "text-muted hover:text-fg"
                  }`}
                >
                  <LayoutGrid className="h-3.5 w-3.5" />
                  Kanban
                </button>
                <button
                  type="button"
                  onClick={() => setVue("gantt")}
                  className={`flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium ${
                    vue === "gantt" ? "bg-emerald-600 text-white" : "text-muted hover:text-fg"
                  }`}
                >
                  <GanttChartSquare className="h-3.5 w-3.5" />
                  Gantt
                </button>
                <button
                  type="button"
                  onClick={() => setVue("calendrier")}
                  className={`flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium ${
                    vue === "calendrier" ? "bg-emerald-600 text-white" : "text-muted hover:text-fg"
                  }`}
                >
                  <CalendarRange className="h-3.5 w-3.5" />
                  Calendrier
                </button>
              </div>
              <div className="ml-auto flex flex-wrap items-center gap-3">
                {colonnes.map((c) => (
                  <span key={c.titre} className="flex items-center gap-1 text-xs text-muted">
                    <span
                      className="h-2 w-2 rounded-full"
                      style={{ background: c.couleur }}
                    />
                    {c.titre} ({c.cartes.length})
                  </span>
                ))}
              </div>
            </div>

            {vue === "kanban" ? (
              colonnes.length === 0 ? (
                <p className="px-4 py-12 text-center text-sm text-muted">
                  Pas de kanban dans cette activité.
                </p>
              ) : (
                <div
                  className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-2"
                  style={{
                    gridTemplateColumns: `repeat(${Math.min(colonnes.length, 4)}, minmax(0, 1fr))`,
                  }}
                >
                  {colonnes.map((col) => (
                    <div
                      key={col.titre}
                      className="flex min-h-64 flex-col border border-bord"
                    >
                      <div className="flex items-center justify-between px-3 py-2.5">
                        <span className="flex items-center gap-2 text-xs font-semibold text-fg">
                          <span
                            className="h-2.5 w-2.5 rounded-full"
                            style={{ background: col.couleur }}
                          />
                          {col.titre}
                        </span>
                        <span className="text-xs font-bold text-muted">
                          {col.cartes.length}
                        </span>
                      </div>
                      <div className="flex flex-1 flex-col gap-2 p-2">
                        {col.cartes.length === 0 ? (
                          <div className="flex flex-1 items-center justify-center py-6">
                            <p className="text-xs text-muted">—</p>
                          </div>
                        ) : (
                          col.cartes.map((carte, i) => (
                            <div
                              key={i}
                              className="border border-bord bg-surface p-3 shadow-sm"
                              style={{ borderLeft: `4px solid ${carte.couleur}` }}
                            >
                              <div className="mb-1 flex items-center justify-between gap-2">
                                <p className="text-xs font-semibold text-fg">{carte.titre}</p>
                                {carte.points !== undefined && (
                                  <span className="rounded bg-fg/10 px-1.5 text-[10px] text-muted">
                                    {carte.points} pts
                                  </span>
                                )}
                              </div>
                              {carte.description && (
                                <p className="text-[11px] text-muted">{carte.description}</p>
                              )}
                              {carte.badge && (
                                <span
                                  className="mt-1 inline-block rounded px-1.5 text-[10px] font-medium"
                                  style={{ color: carte.couleur, background: `${carte.couleur}1a` }}
                                >
                                  {carte.badge}
                                </span>
                              )}
                            </div>
                          ))
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )
            ) : vue === "calendrier" ? (
              <Calendrier
                evenements={evenements}
                couranteCle={courante.cle ?? ""}
                onSelect={setDate}
              />
            ) : (
              <GanttVue taches={tachesGantt} />
            )}
          </SurfaceCard>
        </>
      )}
    </div>
  );
}

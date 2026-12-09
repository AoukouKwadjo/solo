import { Activity } from "lucide-react";

import { Markdown } from "../../components/Markdown";
import { SurfaceCard } from "../../components/SurfaceCard";
import type { NoeudConnaissance } from "../connaissance/RenduElement";

const s = (v: unknown, d = ""): string => (typeof v === "string" ? v : d);
const n = (v: unknown): number | undefined =>
  typeof v === "number" ? v : undefined;

interface Tache {
  titre: string;
  description: string;
  points?: number;
  statut: string;
  couleur: string;
}

interface Stat {
  label: string;
  valeur: string;
}

/** Métriques du sprint → cartes stat (uniquement les champs renseignés). */
function lireStats(props: Record<string, unknown>): Stat[] {
  const champs: [string, string, string?][] = [
    ["completes", "Complétés"],
    ["engages", "Engagés"],
    ["capacite", "Capacité"],
    ["progression", "Progression", "%"],
    ["joursRestants", "Jours restants"],
  ];
  return champs
    .map(([cle, label, suffixe]) => ({ cle, label, suffixe }))
    .filter((c) => n(props[c.cle]) !== undefined)
    .map((c) => ({
      label: c.label,
      valeur: `${n(props[c.cle])}${c.suffixe ?? ""}`,
    }));
}

/** Tâches issues des colonnes du kanban, mais rendues en **cartes** (le kanban
 *  lui-même n'est pas affiché ici — il vit dans l'onglet Activités). Le titre de
 *  la colonne devient le statut, sa couleur l'accent de la carte. */
function lireTaches(enfants: NoeudConnaissance[]): Tache[] {
  const kanban = enfants.find((e) => e.type_code === "kanban");
  const colonnes = Array.isArray(kanban?.props.colonnes)
    ? (kanban!.props.colonnes as unknown[])
    : [];
  const out: Tache[] = [];
  for (const col of colonnes) {
    const c = col as Record<string, unknown>;
    const statut = s(c.titre);
    const couleur = s(c.couleur) || "#94a3b8";
    const cartes = Array.isArray(c.cartes) ? c.cartes : [];
    for (const ca of cartes) {
      const o = ca as Record<string, unknown>;
      out.push({
        titre: s(o.titre),
        description: s(o.description),
        points: n(o.points),
        statut,
        couleur,
      });
    }
  }
  return out;
}

/** Section « Activité récente » de la fiche : ce qui a été fait, pourquoi, et
 *  l'état actuel — présenté en cartes (stats + tâches). Pas de kanban ici. */
export function ActiviteRecente({ node }: { node?: NoeudConnaissance }) {
  const enfants = node?.enfants ?? [];

  const titre = enfants.find((e) => e.type_code === "titre")?.corps;
  const analyse = enfants
    .filter((e) => ["analyse", "narratif", "note", "doc"].includes(e.type_code))
    .map((e) => e.corps)
    .filter(Boolean)
    .join("\n\n");
  const sprint = enfants.find((e) => e.type_code === "sprint");
  const stats = sprint ? lireStats(sprint.props) : [];
  const taches = lireTaches(enfants);

  const vide = !node || (!titre && !analyse && stats.length === 0 && taches.length === 0);

  return (
    <SurfaceCard>
      <div className="flex items-center justify-between">
        <div>
          <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
            Activité récente
          </p>
          <h3 className="text-lg font-bold text-fg">{titre ?? node?.cle ?? "—"}</h3>
          {titre && node?.cle && (
            <p className="text-xs text-muted">{node.cle}</p>
          )}
        </div>
        <Activity className="h-6 w-6 text-emerald-500" />
      </div>

      {vide ? (
        <p className="text-sm text-muted italic">
          Aucune activité enregistrée. Renseignez{" "}
          <code className="rounded bg-fg/10 px-1">.solo/activite/&lt;date&gt;.md</code>{" "}
          (ce qui a été fait, pourquoi, état actuel).
        </p>
      ) : (
        <div className="space-y-4">
          {analyse && (
            <div className="text-sm leading-relaxed text-muted [&_strong]:text-fg">
              <Markdown>{analyse}</Markdown>
            </div>
          )}

          {stats.length > 0 && (
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
              {stats.map((st) => (
                <div
                  key={st.label}
                  className="border border-bord bg-surface px-3 py-2"
                >
                  <p className="text-[10px] font-semibold tracking-wide text-muted uppercase">
                    {st.label}
                  </p>
                  <p className="text-xl font-bold text-fg">{st.valeur}</p>
                </div>
              ))}
            </div>
          )}

          {taches.length > 0 && (
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              {taches.map((t, i) => (
                <div
                  key={i}
                  className="border border-bord bg-surface p-3 shadow-sm"
                  style={{ borderLeft: `3px solid ${t.couleur}` }}
                >
                  <div className="mb-1 flex items-center justify-between gap-2">
                    <span
                      className="inline-flex items-center gap-1 text-[10px] font-semibold tracking-wide uppercase"
                      style={{ color: t.couleur }}
                    >
                      <span
                        className="h-1.5 w-1.5 rounded-full"
                        style={{ background: t.couleur }}
                      />
                      {t.statut}
                    </span>
                    {t.points !== undefined && (
                      <span className="rounded bg-fg/10 px-1.5 text-[10px] font-medium text-muted">
                        {t.points} pts
                      </span>
                    )}
                  </div>
                  <p className="text-sm font-semibold text-fg">{t.titre}</p>
                  {t.description && (
                    <p className="mt-0.5 text-xs text-muted">{t.description}</p>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </SurfaceCard>
  );
}

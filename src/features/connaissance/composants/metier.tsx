// Composants métier pilotés par la connaissance (charte Gravel) : kanban + sprint.
// Tout vient des props de l'élément ; aucun rendu codé en dur.

type P = Record<string, unknown>;
const s = (v: unknown, d = ""): string =>
  typeof v === "string" ? v : typeof v === "number" ? String(v) : d;
const num = (v: unknown, d = 0): number => {
  if (typeof v === "number") return v;
  if (typeof v === "string" && v.trim() !== "" && !Number.isNaN(Number(v)))
    return Number(v);
  return d;
};

interface Carte {
  titre?: unknown;
  description?: unknown;
  badge?: unknown;
  couleur?: unknown;
  points?: unknown;
}

function CarteKanban({ carte }: { carte: Carte }) {
  const couleur = s(carte.couleur);
  return (
    <div
      className="rounded-lg border border-bord bg-surface p-2.5 shadow-sm"
      style={couleur ? { borderLeft: `3px solid ${couleur}` } : undefined}
    >
      <div className="flex items-start justify-between gap-2">
        <p className="min-w-0 flex-1 text-sm font-medium text-fg">
          {s(carte.titre)}
        </p>
        {carte.points != null && s(carte.points) !== "" && (
          <span className="shrink-0 rounded-full bg-fg/10 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
            {s(carte.points)} pts
          </span>
        )}
      </div>
      {carte.description != null && s(carte.description) !== "" && (
        <p className="mt-1 text-xs text-muted">{s(carte.description)}</p>
      )}
      {carte.badge != null && s(carte.badge) !== "" && (
        <span
          className="mt-2 inline-flex rounded-full px-2 py-0.5 text-[10px] font-semibold"
          style={{
            background: couleur ? `${couleur}22` : "var(--c-surface2)",
            color: couleur || "var(--c-muted)",
          }}
        >
          {s(carte.badge)}
        </span>
      )}
    </div>
  );
}

/** Tableau kanban : props.colonnes = [{ titre, couleur?, cartes:[…] }]. */
export function Kanban({ props }: { props: P }) {
  const colonnes = Array.isArray(props.colonnes) ? (props.colonnes as P[]) : [];
  if (colonnes.length === 0) return null;
  return (
    <div className="flex gap-3 overflow-x-auto pb-2">
      {colonnes.map((col, i) => {
        const cartes = Array.isArray(col.cartes) ? (col.cartes as Carte[]) : [];
        const couleur = s(col.couleur);
        return (
          <div
            key={i}
            className="flex min-w-56 flex-1 flex-col rounded-xl border border-bord bg-surface2 p-2"
          >
            <div className="mb-2 flex items-center gap-2 px-1">
              <span
                className="h-2.5 w-2.5 rounded-full"
                style={{ background: couleur || "var(--c-muted)" }}
              />
              <span className="text-sm font-semibold text-fg">
                {s(col.titre, `Colonne ${i + 1}`)}
              </span>
              <span className="ml-auto rounded-full bg-fg/10 px-1.5 text-xs text-muted">
                {cartes.length}
              </span>
            </div>
            <div className="space-y-2">
              {cartes.map((c, j) => (
                <CarteKanban key={j} carte={c} />
              ))}
            </div>
          </div>
        );
      })}
    </div>
  );
}

function Tuile({
  label,
  valeur,
  classe,
}: {
  label: string;
  valeur: string;
  classe: string;
}) {
  return (
    <div className={`rounded-lg p-2.5 ${classe}`}>
      <div className="text-xs text-muted">{label}</div>
      <div className="text-lg font-bold">{valeur}</div>
    </div>
  );
}

/** Stats de sprint (charte Gravel sprint-stats) : capacité / engagés / complétés
 *  + progression + jours restants (couleur selon urgence). */
export function Sprint({ props }: { props: P }) {
  const capacite = num(props.capacite);
  const engages = num(props.engages);
  const completes = num(props.completes);
  const progression = props.progression != null
    ? num(props.progression)
    : capacite > 0
      ? Math.round((completes / capacite) * 100)
      : 0;
  const actif = s(props.statut) === "actif" || s(props.statut) === "active";
  const jours = num(props.joursRestants);
  const enRetard = jours < 0;
  const urgent = jours >= 0 && jours <= 3;

  return (
    <div className="space-y-3 rounded-xl border border-bord bg-surface2 p-4">
      {props.nom != null && s(props.nom) !== "" && (
        <h4 className="font-semibold text-fg">{s(props.nom)}</h4>
      )}
      <div className="grid grid-cols-2 gap-2">
        <Tuile
          label="Capacité"
          valeur={String(capacite)}
          classe="bg-purple-500/10 text-purple-400"
        />
        <Tuile
          label="Engagés"
          valeur={String(engages)}
          classe="bg-sky-500/10 text-sky-400"
        />
      </div>
      <div className="rounded-lg bg-emerald-500/10 p-2.5">
        <div className="text-xs text-muted">Complétés</div>
        <div className="text-lg font-bold text-emerald-400">{completes}</div>
        <div className="text-xs text-emerald-400">{progression}% du sprint</div>
        <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-fg/10">
          <div
            className="h-full rounded-full bg-emerald-400"
            style={{ width: `${Math.min(100, Math.max(0, progression))}%` }}
          />
        </div>
      </div>
      {actif && (
        <div className="border-t border-bord pt-2">
          <div className="text-xs text-muted">Jours restants</div>
          <div
            className={`text-2xl font-bold ${
              enRetard
                ? "text-rose-400"
                : urgent
                  ? "text-amber-400"
                  : "text-fg"
            }`}
          >
            {Math.abs(jours)}
          </div>
          {enRetard && <div className="text-xs text-rose-400">En retard</div>}
        </div>
      )}
    </div>
  );
}

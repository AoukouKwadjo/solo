import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  BookOpen,
  CheckCircle2,
  FileSearch,
  Hash,
  ListChecks,
  Search,
  UsersRound,
  X,
} from "lucide-react";

import { Badge, Select, TextInput } from "../../components/ui";
import { Markdown } from "../../components/Markdown";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import type { ElementConnaissance, FichePersona } from "../../types";
import { BadgePreuve, BoutonSync } from "../modules/onglets/Persona";
import { Bloc, Pile } from "../modules/onglets/cadre";
import {
  COULEUR_VERDICT,
  LIBELLE_AXE,
  LIBELLE_SEVERITE,
  LIBELLE_VERDICT,
  RANG_SEVERITE,
  auditsDe,
  constatsDe,
  type Scenario,
  type Axe,
  type Constat,
} from "./avis";
import { useCorpus } from "./useCorpus";
import { useRevision } from "../../stores/connaissance";
import { useIdeationStore } from "../../stores/ideation";
import { BadgeIdeation } from "../idee/composants/BadgeIdeation";
import { ModalIdeation, type ResumeIdeation } from "../idee/composants/ModalIdeation";
import { usePageActive } from "../windows/page-active";

// Persona › Analyses — ce que les audits disent du produit, du point de vue de
// ses utilisateurs réels.
//
// Tout vient des audits `.solo/audit/` (`/analyse-personas`,
// `/solo-ideation-personas`) : la page ne calcule que des comptes et des
// regroupements, elle ne juge rien. Elle répond dans l'ordre aux questions
// qu'on se pose devant un audit : combien, qui est touché, où ça se concentre,
// par où commencer — puis le détail de chaque constat.

/** Sévérités, de la plus grave à la plus légère (ordre d'affichage). */
const SEVERITES = ["critique", "eleve", "moyen", "faible", "info"] as const;

/** Couleur d'état d'une sévérité — toujours accompagnée de son libellé. */
const FOND_SEVERITE: Record<string, string> = {
  critique: "bg-red-600",
  eleve: "bg-orange-500",
  moyen: "bg-amber-400",
  faible: "bg-sky-500",
  info: "bg-slate-400",
};

const BADGE_SEVERITE: Record<string, "failure" | "warning" | "info" | "gray"> = {
  critique: "failure",
  eleve: "failure",
  moyen: "warning",
  faible: "info",
};

/** Rampe séquentielle (une teinte) pour les cartes de densité. */
const RAMPE = [
  "bg-purple-500/10",
  "bg-purple-500/25",
  "bg-purple-500/40",
  "bg-purple-500/60",
  "bg-purple-600/85 text-white",
];

function rampe(n: number, max: number): string {
  if (n === 0) return "";
  return RAMPE[Math.min(RAMPE.length - 1, Math.floor(((n - 1) / Math.max(1, max)) * RAMPE.length))];
}

const ORDRE_EFFORT = ["XS", "S", "M", "L", "XL"];

/** Une preuve qui désigne un fichier (`Foo.php:12`, `routes/web.php`) s'affiche
 *  en code ; une source citée en prose reste du texte. */
function estFichier(p: string): boolean {
  return p.length < 120 && /(^|\s)[\w./-]+\.[a-z]{2,5}(:\d+(-\d+)?)?(\s|$|\()|^[\w.-]+\/[\w./-]+/.test(p);
}

/** Personas montrés d'emblée dans « Qui est touché ». */
const LIGNES_MAX = 12;

interface Filtres {
  persona: string;
  axe: Axe | "";
  severite: string;
  app: string;
  priorite: string;
  effort: string;
  texte: string;
}

const AUCUN: Filtres = {
  persona: "",
  axe: "",
  severite: "",
  app: "",
  priorite: "",
  effort: "",
  texte: "",
};

/** Un constat est « grave » à partir de élevé. */
const grave = (c: Constat) => (RANG_SEVERITE[c.severite] ?? 0) >= 3 || c.verdict === "rejette";

export function PersonaAnalyses({ projetId }: { projetId: number }) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const { corpus } = useCorpus(projetId);
  const [elements, setElements] = useState<ElementConnaissance[] | null>(null);
  // `null` = le plus récent ; `""` = tous les audits.
  const [choixAudit, setChoixAudit] = useState<string | null>(null);
  const [f, setF] = useState<Filtres>(AUCUN);
  const [sync, setSync] = useState(false);

  const revision = useRevision(projetId);
  const charger = useCallback(
    () =>
      connaissanceApi
        .lister(projetId)
        .then(setElements)
        .catch((e) => {
          notifier(String(e), "erreur");
          setElements([]);
        }),
    [projetId, notifier, revision],
  );
  useEffect(() => {
    void charger();
  }, [charger]);

  const tous = useMemo(() => (elements ? constatsDe(elements) : []), [elements]);
  const tousAudits = useMemo(() => (elements ? auditsDe(elements, tous) : []), [elements, tous]);

  // Une idéation jugée par les personas a SON audit : on les choisit comme dans
  // l'onglet Idéation, par la même pastille et le même store — choisir ici
  // choisit là-bas, et inversement. Aucune n'en cache une autre.
  const pageActive = usePageActive();
  const ideationCourante = useIdeationStore((s) => s.courante[projetId] ?? "");
  const choisirIdeation = useIdeationStore((s) => s.choisirIdeation);
  const ideations = useMemo<ResumeIdeation[]>(() => {
    const m = new Map<string, ResumeIdeation>();
    for (const a of tousAudits) {
      if (!a.ideation) continue;
      const r = m.get(a.ideation) ?? { nom: a.ideation, date: "", elements: 0 };
      if (a.date > r.date) r.date = a.date;
      r.elements += tous.filter((c) => c.auditCle === a.cle).length;
      m.set(a.ideation, r);
    }
    return [...m.values()].sort((a, b) => b.date.localeCompare(a.date) || a.nom.localeCompare(b.nom));
  }, [tousAudits, tous]);
  // Même règle que l'onglet Idéation : sans choix, la plus récente ; « toutes »
  // (`""`, choisi dans la modal) est un choix et se respecte.
  const dejaChoisie = useIdeationStore((s) => projetId in s.courante);
  useEffect(() => {
    if (!dejaChoisie && ideations.length > 0) choisirIdeation(projetId, ideations[0].nom);
  }, [ideations, dejaChoisie, projetId, choisirIdeation]);

  const audits = useMemo(
    () => (ideationCourante ? tousAudits.filter((a) => a.ideation === ideationCourante) : tousAudits),
    [tousAudits, ideationCourante],
  );
  // Un choix d'audit ne survit pas au changement d'idéation.
  useEffect(() => setChoixAudit(null), [ideationCourante]);
  const auditChoisi =
    choixAudit !== null && (choixAudit === "" || audits.some((a) => a.cle === choixAudit))
      ? choixAudit
      : audits[0]?.cle ?? "";
  const setAuditChoisi = setChoixAudit;

  // Toutes les fiches de tous les corpus : un code cité doit retrouver son nom.
  const fiches = useMemo(() => {
    const m = new Map<string, FichePersona>();
    for (const c of corpus ?? []) for (const fi of c.rapport.fiches) if (!m.has(fi.code)) m.set(fi.code, fi);
    return m;
  }, [corpus]);

  const deLAudit = useMemo(() => {
    if (auditChoisi) return tous.filter((c) => c.auditCle === auditChoisi);
    const cles = new Set(audits.map((a) => a.cle));
    return tous.filter((c) => cles.has(c.auditCle));
  }, [tous, audits, auditChoisi]);

  // Second sélecteur : les scénarios de l'idéation choisie. Leur liste et leur
  // ordre viennent de l'audit (`scenarios:`) ; un code cité mais non déclaré
  // s'ajoute à la fin plutôt que de disparaître.
  const scenarios = useMemo<Scenario[]>(() => {
    const declares = audits.flatMap((a) => (!auditChoisi || a.cle === auditChoisi ? a.scenarios : []));
    const liste = [...new Map(declares.map((s) => [s.code, s])).values()];
    for (const c of deLAudit)
      if (c.scenario && !liste.some((s) => s.code === c.scenario)) liste.push({ code: c.scenario, titre: c.scenario });
    return liste;
  }, [audits, auditChoisi, deLAudit]);
  const [choixScenario, setChoixScenario] = useState("");
  useEffect(() => setChoixScenario(""), [ideationCourante, auditChoisi]);
  const scenarioChoisi = scenarios.some((s) => s.code === choixScenario) ? choixScenario : "";

  const base = useMemo(
    () => (scenarioChoisi ? deLAudit.filter((c) => c.scenario === scenarioChoisi) : deLAudit),
    [deLAudit, scenarioChoisi],
  );

  const visibles = useMemo(() => {
    const t = f.texte.trim().toLowerCase();
    return base
      .filter(
        (c) =>
          (!f.persona || c.personas.includes(f.persona)) &&
          (!f.axe || c.axe === f.axe) &&
          (!f.severite || c.severite === f.severite) &&
          (!f.app || c.parents === f.app) &&
          (!f.priorite || c.priorite === f.priorite) &&
          (!f.effort || c.effort === f.effort) &&
          (!t ||
            [c.ref, c.titre, c.resume, c.constat, c.contreMesure, c.parents]
              .join(" ")
              .toLowerCase()
              .includes(t)),
      )
      .sort(
        (a, b) =>
          (RANG_SEVERITE[b.severite] ?? 0) - (RANG_SEVERITE[a.severite] ?? 0) ||
          (a.priorite || "P9").localeCompare(b.priorite || "P9") ||
          a.ref.localeCompare(b.ref, undefined, { numeric: true }),
      );
  }, [base, f]);

  const synchroniser = () => {
    setSync(true);
    connaissanceApi
      .ingererCategorie(projetId, "audit")
      .then((n) => notifier(`${n} audit(s) synchronisé(s).`, "succes"))
      .then(charger)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setSync(false));
  };

  if (!elements || !corpus) return <Pile><p className="text-xs text-muted">Chargement…</p></Pile>;

  const basculer = <K extends keyof Filtres>(cle: K, valeur: Filtres[K]) =>
    setF((p) => ({ ...p, [cle]: p[cle] === valeur ? AUCUN[cle] : valeur }));
  const actifs = (Object.keys(AUCUN) as (keyof Filtres)[]).filter((k) => f[k] !== AUCUN[k]).length;
  const auditCourant = audits.find((a) => a.cle === auditChoisi) ?? (audits.length === 1 ? audits[0] : null);

  return (
    <Pile>
      <Bloc>
        <div className="flex flex-wrap items-center gap-2">
          <h4 className="text-sm font-semibold text-fg">Analyses par personas</h4>
          {ideations.length > 0 && <BadgeIdeation projetId={projetId} />}
          {scenarios.length > 0 && (
            <label className="flex items-center gap-2">
              <span className="shrink-0 text-xs font-medium text-muted">Scénario</span>
              <Select
                sizing="sm"
                value={scenarioChoisi}
                onChange={(e) => {
                  setChoixScenario(e.target.value);
                  setF(AUCUN);
                }}
              >
                <option value="">Tous les scénarios ({scenarios.length})</option>
                {scenarios.map((s) => (
                  <option key={s.code} value={s.code}>
                    {s.titre}
                  </option>
                ))}
              </Select>
            </label>
          )}
          {audits.length > 1 && (
            <label className="flex min-w-0 flex-1 items-center gap-2">
              <span className="shrink-0 text-xs font-medium text-muted">Audit</span>
              <Select
                className="w-full max-w-xl"
                sizing="sm"
                value={auditChoisi}
                onChange={(e) => {
                  setAuditChoisi(e.target.value);
                  setF(AUCUN);
                }}
              >
                {audits.map((a) => (
                  <option key={a.cle} value={a.cle}>
                    {a.date} — {a.titre}
                  </option>
                ))}
                <option value="">
                  {ideationCourante ? `Tous les audits de ${ideationCourante}` : "Tous les audits"} ({audits.length})
                </option>
              </Select>
            </label>
          )}
          <span className="ml-auto">
            <BoutonSync sync={sync} onClick={synchroniser} />
          </span>
        </div>
        {tous.length > 0 && audits.length === 0 && (
          <p className="mt-2 text-xs text-muted">
            L'idéation <span className="font-semibold text-fg">{ideationCourante}</span> n'a pas
            encore été jugée par les personas. Choisis une autre idéation, ou lance{" "}
            <code className="rounded bg-fg/10 px-1">/solo-ideation-personas {ideationCourante}</code>.
          </p>
        )}
        {tous.length === 0 && (
          <p className="mt-2 text-xs text-muted">
            Aucune analyse ne cite encore ces personas. Lance{" "}
            <code className="rounded bg-fg/10 px-1">/analyse-personas</code> : il juge
            l'existant depuis le quotidien de chaque persona et écrit un audit dans{" "}
            <code className="rounded bg-fg/10 px-1">.solo/audit/</code>. Pour faire juger une
            idéation par les personas, étape par étape :{" "}
            <code className="rounded bg-fg/10 px-1">/solo-ideation-personas</code>.
          </p>
        )}
      </Bloc>

      {base.length > 0 && (
        <>
          <Chiffres base={base} fiches={fiches} />

          {auditCourant?.analyse && (
            <Bloc>
              <details>
                <summary className="cursor-pointer text-sm font-semibold text-fg">
                  Synthèse de l'audit
                  <span className="ml-2 text-xs font-normal text-muted">{auditCourant.titre}</span>
                </summary>
                <div className="mt-2 text-sm text-fg">
                  <Markdown>{auditCourant.analyse}</Markdown>
                </div>
              </details>
            </Bloc>
          )}

          <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
            <QuiEstTouche
              base={base}
              fiches={fiches}
              choisi={f.persona}
              onChoisir={(p) => basculer("persona", p)}
            />
            <div className="flex flex-col gap-3">
              <OuCaSeConcentre
                base={base}
                filtres={f}
                onChoisir={(app, axe) =>
                  setF((p) =>
                    p.app === app && p.axe === axe ? { ...p, app: "", axe: "" } : { ...p, app, axe },
                  )
                }
              />
              <ParOuCommencer
                base={base}
                filtres={f}
                onChoisir={(priorite, effort) =>
                  setF((p) =>
                    p.priorite === priorite && p.effort === effort
                      ? { ...p, priorite: "", effort: "" }
                      : { ...p, priorite, effort },
                  )
                }
              />
            </div>
          </div>

          <BarreFiltres
            base={base}
            fiches={fiches}
            f={f}
            setF={setF}
            basculer={basculer}
            actifs={actifs}
            nb={visibles.length}
          />

          {visibles.map((c, i) => (
            <CarteConstat
              key={`${c.auditCle}-${c.ref || c.nom}-${i}`}
              c={c}
              fiches={fiches}
              plusieursAudits={!auditChoisi && audits.length > 1}
              onPersona={(p) => basculer("persona", p)}
            />
          ))}
          {visibles.length === 0 && (
            <Bloc>
              <p className="py-4 text-center text-xs text-muted">Aucun constat pour ces filtres.</p>
            </Bloc>
          )}
        </>
      )}
      {pageActive && ideations.length > 0 && <ModalIdeation projetId={projetId} ideations={ideations} />}
    </Pile>
  );
}

/* ── Chiffres clés ───────────────────────────────────────────────────────── */

function Chiffres({ base, fiches }: { base: Constat[]; fiches: Map<string, FichePersona> }) {
  const parSev = (s: string) => base.filter((c) => c.severite === s).length;
  const touches = new Set(base.flatMap((c) => c.personas));
  const expo = new Map<string, number>();
  for (const c of base) for (const p of c.personas) expo.set(p, (expo.get(p) ?? 0) + 1);
  const [plus, n] = [...expo.entries()].sort((a, b) => b[1] - a[1])[0] ?? ["", 0];
  const urgents = base.filter((c) => c.priorite === "P0" || c.priorite === "P1");
  const rapides = urgents.filter((c) => c.effort === "S" || c.effort === "XS").length;
  const total = fiches.size;

  return (
    <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
      <Tuile
        valeur={String(base.length)}
        libelle={base.length > 1 ? "constats" : "constat"}
        detail={`${parSev("critique")} critiques · ${parSev("eleve")} élevés`}
      />
      <Tuile
        valeur={total ? `${touches.size}/${total}` : String(touches.size)}
        libelle="personas touchés"
        detail={total ? `${total - [...touches].filter((p) => fiches.has(p)).length} sans constat` : "corpus non trouvé"}
      />
      <Tuile
        valeur={plus || "—"}
        libelle={fiches.get(plus)?.nom ?? "le plus exposé"}
        detail={plus ? `${n} constats, le persona le plus exposé` : ""}
      />
      <Tuile
        valeur={String(urgents.length)}
        libelle="à traiter d'abord (P0, P1)"
        detail={urgents.length ? `dont ${rapides} à effort court` : "aucune priorité déclarée"}
      />
    </div>
  );
}

function Tuile({ valeur, libelle, detail }: { valeur: string; libelle: string; detail: string }) {
  return (
    <Bloc>
      <div className="text-2xl font-semibold text-fg tabular-nums">{valeur}</div>
      <div className="truncate text-xs font-medium text-fg">{libelle}</div>
      {detail && <div className="mt-0.5 truncate text-[11px] text-muted">{detail}</div>}
    </Bloc>
  );
}

/* ── Qui est touché ──────────────────────────────────────────────────────── */

function LegendeSeverite({ presentes }: { presentes: string[] }) {
  return (
    <div className="flex flex-wrap gap-3 text-[11px] text-muted">
      {SEVERITES.filter((s) => presentes.includes(s)).map((s) => (
        <span key={s} className="flex items-center gap-1">
          <span className={`h-2.5 w-2.5 rounded-sm ${FOND_SEVERITE[s]}`} />
          {LIBELLE_SEVERITE[s]}
        </span>
      ))}
    </div>
  );
}

function QuiEstTouche({
  base,
  fiches,
  choisi,
  onChoisir,
}: {
  base: Constat[];
  fiches: Map<string, FichePersona>;
  choisi: string;
  onChoisir: (p: string) => void;
}) {
  const lignes = new Map<string, Record<string, number>>();
  for (const c of base)
    for (const p of c.personas) {
      const l = lignes.get(p) ?? {};
      l[c.severite] = (l[c.severite] ?? 0) + 1;
      lignes.set(p, l);
    }
  const total = (l: Record<string, number>) => Object.values(l).reduce((a, b) => a + b, 0);
  const poids = (l: Record<string, number>) =>
    Object.entries(l).reduce((a, [s, n]) => a + n * (1 + (RANG_SEVERITE[s] ?? 0)), 0);
  const tries = [...lignes.entries()].sort((a, b) => poids(b[1]) - poids(a[1]));
  const max = Math.max(1, ...tries.map(([, l]) => total(l)));
  const sans = [...fiches.values()].filter((fi) => !lignes.has(fi.code));
  const presentes = [...new Set(base.map((c) => c.severite))];
  const [tout, setTout] = useState(false);
  // Le persona choisi reste visible même s'il est au-delà des premiers.
  const montres = tout ? tries : tries.filter(([code], i) => i < LIGNES_MAX || code === choisi);

  return (
    <Bloc>
      <div className="mb-2 flex flex-wrap items-baseline gap-2">
        <h4 className="text-sm font-semibold text-fg">Qui est touché</h4>
        <span className="text-[11px] text-muted">
          trié par gravité (un constat critique pèse plus qu'un faible) · clique pour filtrer
        </span>
      </div>
      <LegendeSeverite presentes={presentes} />
      <ul className="mt-2 space-y-1">
        {montres.map(([code, l]) => {
          const fi = fiches.get(code);
          const actif = choisi === code;
          return (
            <li key={code}>
              <button
                type="button"
                onClick={() => onChoisir(code)}
                aria-pressed={actif}
                className={`grid w-full grid-cols-[minmax(0,11rem)_1fr_2rem] items-center gap-2 rounded px-1.5 py-1 text-left transition hover:bg-fg/5 ${
                  actif ? "bg-purple-500/10 ring-1 ring-purple-400/50" : ""
                } ${choisi && !actif ? "opacity-50" : ""}`}
              >
                <span className="flex min-w-0 items-center gap-1.5 text-xs text-fg">
                  <span className="font-semibold">{code}</span>
                  <span className="truncate text-muted">{fi?.nom ?? ""}</span>
                </span>
                <span className="flex h-3 gap-[2px]">
                  {SEVERITES.filter((s) => l[s]).map((s) => (
                    <span
                      key={s}
                      className={`h-full rounded-[3px] ${FOND_SEVERITE[s]}`}
                      style={{ width: `${(l[s] / max) * 100}%` }}
                      title={`${code}${fi ? ` ${fi.nom}` : ""} — ${l[s]} ${LIBELLE_SEVERITE[s]}`}
                    />
                  ))}
                </span>
                <span className="text-right text-xs text-fg tabular-nums">{total(l)}</span>
              </button>
            </li>
          );
        })}
      </ul>
      {tries.length > LIGNES_MAX && (
        <button
          type="button"
          onClick={() => setTout((v) => !v)}
          className="mt-1 text-xs text-muted hover:text-fg"
        >
          {tout ? "Ne montrer que les plus touchés" : `Voir les ${tries.length - LIGNES_MAX} autres personas touchés`}
        </button>
      )}
      {sans.length > 0 && (
        <div className="mt-3 border-t border-bord pt-2">
          <p className="mb-1.5 text-[11px] text-muted">
            Sans constat ({sans.length}) — persona non concerné par ce périmètre, ou angle mort de
            l'analyse
          </p>
          <div className="flex flex-wrap gap-1.5">
            {sans.map((fi) => (
              <span
                key={fi.code}
                className="flex items-center gap-1 rounded-full border border-bord px-2 py-0.5 text-[11px] text-fg"
                title={fi.role}
              >
                <span className="font-semibold">{fi.code}</span> {fi.nom}
                <BadgePreuve preuve={fi.preuve} />
              </span>
            ))}
          </div>
        </div>
      )}
    </Bloc>
  );
}

/* ── Où ça se concentre ──────────────────────────────────────────────────── */

function OuCaSeConcentre({
  base,
  filtres,
  onChoisir,
}: {
  base: Constat[];
  filtres: Filtres;
  onChoisir: (app: string, axe: Axe) => void;
}) {
  const axes = (["ux", "tech", "fonc", "ideation", "autre"] as Axe[]).filter((a) =>
    base.some((c) => c.axe === a),
  );
  const apps = [...new Set(base.map((c) => c.parents))].sort((a, b) => a.localeCompare(b));
  const n = (app: string, axe: Axe) => base.filter((c) => c.parents === app && c.axe === axe).length;
  const graves = (app: string, axe: Axe) =>
    base.filter((c) => c.parents === app && c.axe === axe && grave(c)).length;
  const max = Math.max(1, ...apps.flatMap((app) => axes.map((a) => n(app, a))));

  return (
    <Bloc>
      <div className="mb-2 flex flex-wrap items-baseline gap-2">
        <h4 className="text-sm font-semibold text-fg">Où ça se concentre</h4>
        <span className="text-[11px] text-muted">nombre de constats · clique une case pour filtrer</span>
      </div>
      <div className="overflow-x-auto">
        <table className="w-full border-separate border-spacing-[2px] text-xs">
          <thead>
            <tr>
              <th className="text-left font-normal text-muted" />
              {axes.map((a) => (
                <th key={a} className="px-1 text-center font-medium text-muted">
                  {LIBELLE_AXE[a]}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {apps.map((app) => (
              <tr key={app || "—"}>
                <th className="max-w-40 truncate pr-2 text-left font-normal text-fg" title={app}>
                  {app || "Ensemble"}
                </th>
                {axes.map((a) => {
                  const k = n(app, a);
                  const g = graves(app, a);
                  const actif = filtres.app === app && filtres.axe === a;
                  return (
                    <td key={a} className="p-0">
                      <button
                        type="button"
                        disabled={k === 0}
                        onClick={() => onChoisir(app, a)}
                        aria-pressed={actif}
                        title={`${app || "Ensemble"} · ${LIBELLE_AXE[a]} — ${k} constat(s), dont ${g} grave(s)`}
                        className={`h-8 w-full min-w-12 rounded tabular-nums transition ${
                          k ? `${rampe(k, max)} hover:ring-1 hover:ring-purple-400` : "bg-fg/[0.03] text-muted/40"
                        } ${actif ? "ring-2 ring-purple-500" : ""}`}
                      >
                        {k || "·"}
                        {g > 0 && <span className="ml-0.5 text-[10px] opacity-80">({g}!)</span>}
                      </button>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="mt-1.5 text-[11px] text-muted">(n!) = constats critiques ou élevés.</p>
    </Bloc>
  );
}

/* ── Par où commencer ────────────────────────────────────────────────────── */

function ParOuCommencer({
  base,
  filtres,
  onChoisir,
}: {
  base: Constat[];
  filtres: Filtres;
  onChoisir: (priorite: string, effort: string) => void;
}) {
  const avec = base.filter((c) => c.priorite);
  if (avec.length === 0) return null;
  const priorites = [...new Set(avec.map((c) => c.priorite))].sort();
  const efforts = [...new Set(avec.map((c) => c.effort || "?"))].sort(
    (a, b) => (ORDRE_EFFORT.indexOf(a) + 99) % 99 - ((ORDRE_EFFORT.indexOf(b) + 99) % 99),
  );
  const n = (p: string, e: string) => avec.filter((c) => c.priorite === p && (c.effort || "?") === e).length;
  const max = Math.max(1, ...priorites.flatMap((p) => efforts.map((e) => n(p, e))));

  return (
    <Bloc>
      <div className="mb-2 flex flex-wrap items-baseline gap-2">
        <h4 className="text-sm font-semibold text-fg">Par où commencer</h4>
        <span className="text-[11px] text-muted">priorité × effort, déclarés par l'audit</span>
      </div>
      <table className="w-full border-separate border-spacing-[2px] text-xs">
        <thead>
          <tr>
            <th />
            {efforts.map((e) => (
              <th key={e} className="text-center font-medium text-muted">
                effort {e}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {priorites.map((p) => (
            <tr key={p}>
              <th className="pr-2 text-left font-medium text-fg">{p}</th>
              {efforts.map((e) => {
                const k = n(p, e);
                const actif = filtres.priorite === p && filtres.effort === e;
                const rapide = (p === "P0" || p === "P1") && (e === "S" || e === "XS");
                return (
                  <td key={e} className="p-0">
                    <button
                      type="button"
                      disabled={k === 0}
                      onClick={() => onChoisir(p, e === "?" ? "" : e)}
                      aria-pressed={actif}
                      title={`${p} · effort ${e} — ${k} constat(s)${rapide && k ? " · gain rapide" : ""}`}
                      className={`h-8 w-full min-w-12 rounded tabular-nums transition ${
                        k ? `${rampe(k, max)} hover:ring-1 hover:ring-purple-400` : "bg-fg/[0.03] text-muted/40"
                      } ${actif ? "ring-2 ring-purple-500" : ""} ${rapide && k ? "outline outline-1 outline-emerald-500/70" : ""}`}
                    >
                      {k || "·"}
                    </button>
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
      <p className="mt-1.5 text-[11px] text-muted">
        Liseré vert : priorité haute à effort court, les gains rapides.
      </p>
    </Bloc>
  );
}

/* ── Filtres ─────────────────────────────────────────────────────────────── */

function BarreFiltres({
  base,
  fiches,
  f,
  setF,
  basculer,
  actifs,
  nb,
}: {
  base: Constat[];
  fiches: Map<string, FichePersona>;
  f: Filtres;
  setF: (f: Filtres | ((p: Filtres) => Filtres)) => void;
  basculer: <K extends keyof Filtres>(cle: K, valeur: Filtres[K]) => void;
  actifs: number;
  nb: number;
}) {
  const codes = [...new Set(base.flatMap((c) => c.personas))].sort(
    (a, b) => Number(a.slice(1)) - Number(b.slice(1)),
  );
  const apps = [...new Set(base.map((c) => c.parents).filter(Boolean))].sort();
  const axes = [...new Set(base.map((c) => c.axe))];
  const severites = SEVERITES.filter((s) => base.some((c) => c.severite === s));

  return (
    <Bloc>
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-48 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-2 h-3.5 w-3.5 -translate-y-1/2 text-muted" />
          <TextInput
            sizing="sm"
            className="pl-7"
            placeholder="Chercher (référence, mot, fichier…)"
            value={f.texte}
            onChange={(e) => setF((p) => ({ ...p, texte: e.target.value }))}
          />
        </div>
        {codes.length > 0 && (
          <Select
            className="w-auto max-w-56"
            sizing="sm"
            value={f.persona}
            onChange={(e) => setF((p) => ({ ...p, persona: e.target.value }))}
          >
            <option value="">Tous les personas</option>
            {codes.map((c) => (
              <option key={c} value={c}>
                {c}
                {fiches.get(c) ? ` — ${fiches.get(c)!.nom}` : ""}
              </option>
            ))}
          </Select>
        )}
        {apps.length > 1 && (
          <Select
            className="w-auto max-w-56"
            sizing="sm"
            value={f.app}
            onChange={(e) => setF((p) => ({ ...p, app: e.target.value }))}
          >
            <option value="">Toutes les parties</option>
            {apps.map((a) => (
              <option key={a} value={a}>
                {a}
              </option>
            ))}
          </Select>
        )}
      </div>
      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        {axes.length > 1 &&
          axes.map((a) => (
            <Puce key={a} actif={f.axe === a} onClick={() => basculer("axe", a)}>
              {LIBELLE_AXE[a]}
            </Puce>
          ))}
        {axes.length > 1 && severites.length > 1 && <span className="mx-1 h-4 w-px bg-bord" />}
        {severites.length > 1 &&
          severites.map((s) => (
            <Puce key={s} actif={f.severite === s} onClick={() => basculer("severite", s)}>
              <span className={`h-2 w-2 rounded-sm ${FOND_SEVERITE[s]}`} />
              {LIBELLE_SEVERITE[s]}
            </Puce>
          ))}
        <span className="ml-auto text-xs text-muted">
          {nb} affiché{nb > 1 ? "s" : ""} sur {base.length}
        </span>
        {actifs > 0 && (
          <button
            type="button"
            onClick={() => setF(AUCUN)}
            className="flex items-center gap-1 rounded-full px-2 py-0.5 text-xs text-muted hover:bg-fg/10 hover:text-fg"
          >
            <X className="h-3 w-3" /> Réinitialiser ({actifs})
          </button>
        )}
      </div>
    </Bloc>
  );
}

function Puce({
  actif,
  onClick,
  children,
}: {
  actif: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={actif}
      className={`flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-xs transition ${
        actif
          ? "border-purple-400 bg-purple-500/15 text-fg"
          : "border-bord text-muted hover:border-fg/40 hover:text-fg"
      }`}
    >
      {children}
    </button>
  );
}

/* ── Un constat ──────────────────────────────────────────────────────────── */

function CarteConstat({
  c,
  fiches,
  plusieursAudits,
  onPersona,
}: {
  c: Constat;
  fiches: Map<string, FichePersona>;
  plusieursAudits: boolean;
  onPersona: (p: string) => void;
}) {
  const idee = c.axe === "ideation";
  return (
    <Bloc>
      <div className="flex flex-wrap items-center gap-1.5">
        {c.ref && (
          <span className="rounded bg-fg/10 px-1.5 py-0.5 font-mono text-[11px] text-fg">{c.ref}</span>
        )}
        {c.verdict ? (
          <Badge color={COULEUR_VERDICT[c.verdict]} size="sm">
            {LIBELLE_VERDICT[c.verdict]}
          </Badge>
        ) : (
          <Badge color={BADGE_SEVERITE[c.severite] ?? "gray"} size="sm">
            <span className={`h-2 w-2 rounded-sm ${FOND_SEVERITE[c.severite] ?? "bg-slate-400"}`} />
            {LIBELLE_SEVERITE[c.severite] ?? c.severite}
          </Badge>
        )}
        {c.priorite && (
          <Badge color="indigo" size="sm" title="Priorité et effort déclarés par l'audit">
            {c.priorite}
            {c.effort && ` · effort ${c.effort}`}
          </Badge>
        )}
        <Badge color="gray" size="sm">
          {idee && c.groupe ? c.groupe : LIBELLE_AXE[c.axe]}
        </Badge>
        {c.nature && <span className="text-[11px] text-muted">{c.nature}</span>}
        {c.certitude && <span className="text-[11px] text-muted italic">{c.certitude}</span>}
        <span className="ml-auto flex flex-wrap gap-1">
          {c.personas.map((p) => (
            <button
              key={p}
              type="button"
              onClick={() => onPersona(p)}
              title={fiches.get(p) ? `${fiches.get(p)!.nom} — ${fiches.get(p)!.role}` : p}
              className="rounded-full bg-purple-500/15 px-2 py-0.5 text-[11px] font-medium text-purple-600 hover:bg-purple-500/25 dark:text-purple-300"
            >
              {p}
              {fiches.get(p) && <span className="ml-1 font-normal opacity-80">{fiches.get(p)!.nom}</span>}
            </button>
          ))}
        </span>
      </div>

      <h5 className="mt-1.5 text-sm font-semibold text-fg">{c.titre}</h5>
      {c.resume && c.resume !== c.titre && <p className="text-xs text-muted">{c.resume}</p>}
      <p className="mt-1 truncate text-[11px] text-muted">
        {[c.parents, plusieursAudits ? `${c.auditDate} · ${c.audit}` : "", c.ideation && `idéation ${c.ideation}`, c.cible]
          .filter(Boolean)
          .join(" · ")}
      </p>

      <details className="group mt-2">
        <summary className="cursor-pointer text-xs text-muted hover:text-fg">
          {idee ? "Voir l'avis du panel" : "Voir le détail"}
        </summary>
        <DetailConstat c={c} fiches={fiches} onPersona={onPersona} />
      </details>
    </Bloc>
  );
}

/* ── Le détail d'un constat : comprendre d'un coup d'œil ─────────────────── */

const LIBELLE_EFFORT: Record<string, string> = {
  XS: "très court",
  S: "court",
  M: "moyen",
  L: "long",
  XL: "très long",
};

/** Les chiffres qui portent le constat (montants, durées, volumes, parts). */
const RE_CHIFFRE =
  /(\d{1,3}(?:[   ]\d{3})+|\d+(?:[.,]\d+)?)\s?(FCFA|F\s?CFA|€|%|jours?|heures?|h|min(?:utes)?|semaines?|mois|ans?|km|kg|tonnes?|visiteurs|personnes|parties|camions?|clients?|nuitées?|entrées|week-ends?)(?![\p{L}\d])/giu;

function chiffresCles(texte: string): string[] {
  const vus = new Set<string>();
  for (const m of texte.matchAll(RE_CHIFFRE)) {
    vus.add(`${m[1].replace(/[  ]/g, " ")} ${m[2]}`);
    if (vus.size >= 6) break;
  }
  return [...vus];
}

/** Les puces d'une contre-mesure, une étape chacune ; `null` si c'est de la prose. */
function etapes(texte: string): string[] | null {
  const l = texte
    .split("\n")
    .map((x) => /^\s*(?:[-*]|\d+[.)])\s+(.*)$/.exec(x)?.[1]?.trim())
    .filter((x): x is string => Boolean(x));
  return l.length > 0 ? l : null;
}

function Fait({ libelle, children }: { libelle: string; children: ReactNode }) {
  return (
    <div className="min-w-0 rounded-lg border border-bord px-2.5 py-1.5">
      <p className="text-[10px] font-semibold tracking-wide text-muted uppercase">{libelle}</p>
      <div className="mt-0.5 truncate text-sm font-medium text-fg">{children}</div>
    </div>
  );
}

function SousSection({
  icone,
  titre,
  children,
}: {
  icone: ReactNode;
  titre: string;
  children: ReactNode;
}) {
  return (
    <div>
      <p className="mb-1.5 flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted uppercase">
        {icone}
        {titre}
      </p>
      {children}
    </div>
  );
}

function DetailConstat({
  c,
  fiches,
  onPersona,
}: {
  c: Constat;
  fiches: Map<string, FichePersona>;
  onPersona: (p: string) => void;
}) {
  const idee = c.axe === "ideation";
  const chiffres = chiffresCles(`${c.constat} ${c.resume}`);
  const fichiers = c.preuves.filter((p) => !idee && estFichier(p));
  const sources = c.preuves.filter((p) => idee || !estFichier(p));
  const pas = etapes(c.contreMesure);
  const sev = c.verdict ? null : c.severite;

  return (
    <div className="mt-3 space-y-4 border-t border-bord pt-3">
      {/* Fiche d'identité */}
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6">
        <Fait libelle={c.verdict ? "Verdict" : "Gravité"}>
          {c.verdict ? (
            <Badge color={COULEUR_VERDICT[c.verdict]} size="sm">
              {LIBELLE_VERDICT[c.verdict]}
            </Badge>
          ) : (
            <span className="flex items-center gap-1.5">
              <span className={`h-2.5 w-2.5 rounded-sm ${FOND_SEVERITE[sev ?? ""] ?? "bg-slate-400"}`} />
              {LIBELLE_SEVERITE[sev ?? ""] ?? sev}
            </span>
          )}
        </Fait>
        {c.priorite && (
          <Fait libelle="Priorité">
            {c.priorite}
            <span className="ml-1 text-xs font-normal text-muted">
              {c.priorite === "P0" ? "immédiat" : c.priorite === "P1" ? "d'abord" : "ensuite"}
            </span>
          </Fait>
        )}
        {c.effort && (
          <Fait libelle="Effort">
            {c.effort}
            <span className="ml-1 text-xs font-normal text-muted">{LIBELLE_EFFORT[c.effort] ?? ""}</span>
          </Fait>
        )}
        {c.nature && <Fait libelle="Nature">{c.nature}</Fait>}
        {c.parents && <Fait libelle="Partie">{c.parents}</Fait>}
        <Fait libelle="Axe">{idee && c.groupe ? c.groupe : LIBELLE_AXE[c.axe]}</Fait>
      </div>

      {chiffres.length > 0 && (
        <SousSection icone={<Hash className="h-3.5 w-3.5" />} titre="Chiffres clés">
          <div className="flex flex-wrap gap-1.5">
            {chiffres.map((x) => (
              <span
                key={x}
                className="rounded-md bg-amber-500/15 px-2 py-1 text-sm font-semibold text-amber-800 tabular-nums dark:text-amber-200"
              >
                {x}
              </span>
            ))}
          </div>
        </SousSection>
      )}

      <SousSection icone={<UsersRound className="h-3.5 w-3.5" />} titre={`Qui est touché (${c.personas.length})`}>
        <div className="flex flex-wrap gap-1.5">
          {c.personas.map((p) => {
            const fi = fiches.get(p);
            return (
              <button
                key={p}
                type="button"
                onClick={() => onPersona(p)}
                title={fi ? `${fi.nom} — ${fi.role}
Clic : ne montrer que ses constats` : p}
                className="flex max-w-72 items-center gap-1.5 rounded-lg border border-purple-400/40 bg-purple-500/5 px-2 py-1 text-left hover:bg-purple-500/15"
              >
                <span className="rounded bg-purple-500/20 px-1.5 text-[11px] font-semibold text-purple-700 dark:text-purple-300">
                  {p}
                </span>
                {fi ? (
                  <span className="min-w-0">
                    <span className="block truncate text-xs font-medium text-fg">{fi.nom}</span>
                    <span className="block truncate text-[11px] text-muted">{fi.role}</span>
                  </span>
                ) : null}
                {fi && <BadgePreuve preuve={fi.preuve} />}
              </button>
            );
          })}
        </div>
      </SousSection>

      {(fichiers.length > 0 || sources.length > 0) && (
        <SousSection
          icone={<FileSearch className="h-3.5 w-3.5" />}
          titre={idee ? "Avis par persona" : "Où on le voit"}
        >
          <div className="flex flex-wrap gap-1.5">
            {fichiers.map((p) => (
              <span
                key={p}
                className="max-w-full truncate rounded-md bg-fg/10 px-2 py-0.5 font-mono text-[11px] text-fg"
                title={p}
              >
                {p}
              </span>
            ))}
          </div>
          {sources.length > 0 && (
            <ul className="mt-1.5 space-y-1">
              {sources.map((p) => (
                <li key={p} className="flex gap-1.5 text-xs text-fg">
                  <BookOpen className="mt-0.5 h-3 w-3 shrink-0 text-muted" />
                  <span className="min-w-0 [&_p]:my-0">
                    <Markdown>{p}</Markdown>
                  </span>
                </li>
              ))}
            </ul>
          )}
        </SousSection>
      )}

      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {c.contreMesure && (
          <SousSection
            icone={<ListChecks className="h-3.5 w-3.5" />}
            titre={idee ? "Pris en compte" : "Que faire"}
          >
            {pas ? (
              <ol className="space-y-1.5">
                {pas.map((x, i) => (
                  <li key={i} className="flex gap-2 text-sm text-fg">
                    <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-indigo-500/15 text-[11px] font-semibold text-indigo-700 dark:text-indigo-300">
                      {i + 1}
                    </span>
                    <span className="min-w-0 [&_p]:my-0">
                      <Markdown>{x}</Markdown>
                    </span>
                  </li>
                ))}
              </ol>
            ) : (
              <div className="text-sm text-fg">
                <Markdown>{c.contreMesure}</Markdown>
              </div>
            )}
          </SousSection>
        )}
        {c.verification && (
          <SousSection
            icone={<CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />}
            titre="C'est réglé quand"
          >
            <div className="rounded-lg border border-emerald-400/40 bg-emerald-500/5 p-2.5 text-sm text-fg">
              <Markdown>{c.verification}</Markdown>
            </div>
          </SousSection>
        )}
      </div>

      {(c.constat || c.description) && (
        <details>
          <summary className="cursor-pointer text-xs text-muted hover:text-fg">
            {idee ? "Lire l'avis complet du panel" : "Lire le constat complet"}
          </summary>
          <div className="mt-1.5 text-sm text-fg">
            <Markdown>{c.constat || c.description}</Markdown>
          </div>
        </details>
      )}
    </div>
  );
}

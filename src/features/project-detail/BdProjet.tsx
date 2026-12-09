import { useCallback, useEffect, useMemo, useState } from "react";
import { Button } from "../../components/ui";
import {
  Database,
  History,
  KeyRound,
  Plug,
  PlugZap,
  RefreshCw,
  Table2,
} from "lucide-react";

import { Markdown } from "../../components/Markdown";
import { Pliable } from "../../components/Pliable";
import { SurfaceCard } from "../../components/SurfaceCard";
import { bdApi, connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import type { AuditBd, ColonneAudit, ConnexionBd, ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import { RenduElement, type NoeudConnaissance } from "../connaissance/RenduElement";
import { categorieDe } from "../windows/pages-projet";
import { TuileErreur } from "../../components/TuileErreur";

interface Props {
  projetId: number;
}

interface ColonneDoc {
  table: string;
  colonne: string;
  type: string;
  cle: string;
}

const str = (v: unknown): string => (typeof v === "string" ? v.trim() : "");
const cleId = (t: string, c: string) => `${t}.${c}`.toLowerCase();
const normType = (t: string) => t.toLowerCase().replace(/\s+/g, "");
/** Date lisible courte « AAAA-MM-JJ HH:MM » depuis l'ISO des snapshots. */
const dateCourte = (iso?: string | null) =>
  iso ? iso.replace("T", " ").slice(0, 16) : "—";

function grouper<T>(items: T[], cle: (t: T) => string): [string, T[]][] {
  const m = new Map<string, T[]>();
  for (const it of items) {
    const k = cle(it);
    const a = m.get(k) ?? [];
    a.push(it);
    m.set(k, a);
  }
  return [...m.entries()];
}

function lireConnexion(nodes: NoeudConnaissance[]): ConnexionBd | null {
  for (const node of [...nodes, ...nodes.flatMap((n) => n.enfants)]) {
    const p = node.props;
    if (str(p.base)) {
      return {
        base: str(p.base),
        host: str(p.host) || null,
        port: typeof p.port === "number" ? p.port : null,
        user: str(p.user) || null,
        password: str(p.password) || null,
      };
    }
  }
  return null;
}

function lireDictDoc(nodes: NoeudConnaissance[]): ColonneDoc[] {
  const out: ColonneDoc[] = [];
  const blocs = nodes.flatMap((n) => n.enfants).filter((e) => e.type_code === "dictionnaire");
  for (const b of blocs) {
    const cols = Array.isArray(b.props.colonnes) ? b.props.colonnes : [];
    for (const c of cols) {
      const o = c as Record<string, unknown>;
      if (str(o.table) && str(o.colonne)) {
        out.push({
          table: str(o.table),
          colonne: str(o.colonne),
          type: str(o.type),
          cle: str(o.cle),
        });
      }
    }
  }
  return out;
}

type Statut = "nouveau" | "modifie" | "ok";
// La différence colore TOUTE la ligne (pas un badge).
const ROW_LIVE: Record<Statut, string> = {
  nouveau: "bg-emerald-500/10",
  modifie: "bg-amber-500/10",
  ok: "odd:bg-surface2/20",
};

// Styles partagés des tableaux de dictionnaire (un par entité), look « chic ».
const TH = "px-3 py-2 text-left text-[11px] font-semibold tracking-wide text-muted uppercase";
const TD = "px-3 py-1.5 align-top";
const TR = "border-b border-bord/60 last:border-0 odd:bg-surface2/20";

function CarteDoc({ node }: { node: NoeudConnaissance }) {
  const titre = node.cle ?? categorieDe(node.type_code);
  return (
    <div className="border border-bord p-3">
      <h3 className="mb-1 text-sm font-bold text-fg">
        {titre.charAt(0).toUpperCase() + titre.slice(1)}
      </h3>
      {node.corps && (
        <div className="text-sm text-muted [&_strong]:text-fg">
          <Markdown>{node.corps}</Markdown>
        </div>
      )}
      {node.enfants
        .filter((e) => e.type_code !== "dictionnaire")
        .map((e) => (
          <RenduElement key={e.id} noeud={e} />
        ))}
    </div>
  );
}

/** Page BD en 2 colonnes (comme la Fiche) : à GAUCHE la connaissance (doc +
 *  dictionnaire documenté), à DROITE l'audit **temps réel** + historique. Le
 *  dictionnaire est rendu **un tableau par entité**, avec marques de diff
 *  connaissance ⟷ réel. L'audit historise les changements de structure. */
export function BdProjet({ projetId }: Props) {
  const projet = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  const notifier = useNotificationsStore((s) => s.notifier);

  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [audit, setAudit] = useState<AuditBd | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const [chargement, setChargement] = useState(false);

  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier]);

  const dbNodes = useMemo(
    () => construireArbre(elements).filter((n) => categorieDe(n.type_code) === "db"),
    [elements],
  );
  const connexion = useMemo(() => lireConnexion(dbNodes), [dbNodes]);
  const dictDoc = useMemo(() => lireDictDoc(dbNodes), [dbNodes]);

  const auditer = useCallback(() => {
    if (!connexion) return;
    setChargement(true);
    setErreur(null);
    bdApi
      .auditer(projetId, connexion)
      .then(setAudit)
      .catch((e) => {
        setAudit(null);
        setErreur(String(e));
      })
      .finally(() => setChargement(false));
  }, [connexion, projetId]);

  useEffect(() => {
    auditer();
  }, [auditer]);

  const docMap = useMemo(() => {
    const m = new Map<string, string>();
    dictDoc.forEach((c) => m.set(cleId(c.table, c.colonne), c.type));
    return m;
  }, [dictDoc]);
  const liveSet = useMemo(
    () => new Set((audit?.colonnes ?? []).map((c) => cleId(c.table, c.colonne))),
    [audit],
  );

  const statutLive = (c: ColonneAudit): Statut => {
    const k = cleId(c.table, c.colonne);
    if (!docMap.has(k)) return docMap.size === 0 ? "ok" : "nouveau";
    return normType(docMap.get(k) ?? "") !== normType(c.type_sql) ? "modifie" : "ok";
  };

  const liveParTable = useMemo(
    () => grouper(audit?.colonnes ?? [], (c) => c.table),
    [audit],
  );
  const docParTable = useMemo(() => grouper(dictDoc, (c) => c.table), [dictDoc]);

  // Récap des différences connaissance ⟷ réel (sur quelles entités).
  const recap = useMemo(() => {
    if (!audit || docMap.size === 0) return null;
    const nouveaux = audit.colonnes.filter((c) => !docMap.has(cleId(c.table, c.colonne)));
    const modifies = audit.colonnes.filter((c) => {
      const t = docMap.get(cleId(c.table, c.colonne));
      return t !== undefined && normType(t) !== normType(c.type_sql);
    });
    const absents = dictDoc.filter((c) => !liveSet.has(cleId(c.table, c.colonne)));
    const entites = [
      ...new Set([
        ...nouveaux.map((c) => c.table),
        ...modifies.map((c) => c.table),
        ...absents.map((c) => c.table),
      ]),
    ];
    return {
      total: nouveaux.length + modifies.length + absents.length,
      nouveaux: nouveaux.length,
      modifies: modifies.length,
      absents: absents.length,
      entites,
    };
  }, [audit, docMap, dictDoc, liveSet]);

  if (!projet) {
    return <p className="p-6 text-sm text-muted">Ce projet n'existe plus.</p>;
  }

  const historique = audit?.historique ?? [];

  return (
    <div className="flex h-full flex-col overflow-y-auto bg-surface lg:flex-row lg:overflow-hidden">
      {/* ── GAUCHE : connaissance (documentation + dictionnaire documenté). ── */}
      <div className="space-y-4 p-6 lg:h-full lg:w-1/2 lg:overflow-y-auto">
        <SurfaceCard>
          <div className="flex items-center gap-2">
            <Database className="h-5 w-5 text-sky-500" />
            <div>
              <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                Connaissance
              </p>
              <h2 className="text-lg font-bold text-fg">Base documentée</h2>
            </div>
          </div>
          {dbNodes.length === 0 ? (
            <p className="text-sm text-muted italic">
              Rien dans <code className="rounded bg-fg/10 px-1">.solo/db/</code>. Documentez la
              base (connexion en front-matter, et un bloc <code className="rounded bg-fg/10 px-1">dictionnaire</code>).
            </p>
          ) : (
            <div className="space-y-3">
              {dbNodes.map((n) => (
                <CarteDoc key={n.id} node={n} />
              ))}
            </div>
          )}
        </SurfaceCard>

        <Pliable titre={`Dictionnaire documenté (${dictDoc.length})`}>
          <div className="space-y-3">
          {docParTable.length === 0 ? (
            <p className="text-sm text-muted">
              Aucun bloc <code className="rounded bg-fg/10 px-1">dictionnaire</code>.
            </p>
          ) : (
            docParTable.map(([table, cols]) => (
              <div
                key={table}
                className="overflow-hidden border border-bord shadow-sm"
              >
                <div className="border-b border-bord bg-surface2/60 px-3 py-2 text-sm font-bold text-fg">
                  {table}
                </div>
                <table className="w-full border-collapse text-sm">
                  <thead>
                    <tr className="border-b border-bord bg-surface2/40">
                      <th className={TH}>Colonne</th>
                      <th className={TH}>Type</th>
                      <th className={TH}>Clé</th>
                      <th className={TH}>Date modif</th>
                    </tr>
                  </thead>
                  <tbody>
                    {cols.map((c, i) => {
                      const absent = audit !== null && !liveSet.has(cleId(c.table, c.colonne));
                      return (
                        <tr
                          key={i}
                          className={`${TR} ${absent ? "bg-rose-500/10" : ""}`}
                        >
                          <td className={`${TD} font-medium ${absent ? "text-rose-600" : "text-fg"}`}>
                            {c.colonne}
                          </td>
                          <td className={`${TD} font-mono text-xs text-muted`}>{c.type}</td>
                          <td className={`${TD} text-xs text-muted`}>{c.cle || "—"}</td>
                          <td className={`${TD} text-xs text-muted`}>—</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            ))
          )}
          </div>
        </Pliable>
      </div>

      {/* ── DROITE : audit temps réel (tables + dictionnaire réel + historique). ── */}
      <div className="space-y-4 p-6 lg:h-full lg:w-1/2 lg:overflow-y-auto lg:border-l lg:border-bord">
        <SurfaceCard>
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="flex items-center gap-2">
              {erreur ? (
                <Plug className="h-5 w-5 text-rose-500" />
              ) : (
                <PlugZap className="h-5 w-5 text-emerald-500" />
              )}
              <div>
                <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                  Audit temps réel
                </p>
                <h2 className="text-lg font-bold text-fg">
                  {connexion ? connexion.base : "Base réelle"}
                </h2>
              </div>
            </div>
            <Button color="light" size="sm" onClick={auditer} disabled={chargement || !connexion}>
              <RefreshCw className={`mr-1.5 h-4 w-4 ${chargement ? "animate-spin" : ""}`} />
              Actualiser
            </Button>
          </div>

          {!connexion ? (
            <p className="text-sm text-muted italic">
              Connexion inconnue. Renseignez <code className="rounded bg-fg/10 px-1">base</code>{" "}
              (et host/user/password) dans <code className="rounded bg-fg/10 px-1">.solo/db/</code>.
            </p>
          ) : erreur ? (
            <TuileErreur erreur={erreur} titre="Audit impossible" compacte onReessayer={auditer} />
          ) : (
            <div className="flex flex-wrap gap-2">
              {(audit?.tables ?? []).map((t) => (
                <span
                  key={t.nom}
                  className="inline-flex items-center gap-1.5 border border-bord bg-surface px-2.5 py-1 text-xs"
                >
                  <Table2 className="h-3.5 w-3.5 text-sky-500" />
                  <span className="font-medium text-fg">{t.nom}</span>
                  <span className="text-muted">~{t.lignes}</span>
                </span>
              ))}
              {audit && audit.tables.length === 0 && (
                <p className="text-sm text-muted">Aucune table.</p>
              )}
            </div>
          )}
        </SurfaceCard>

        {audit && (
          <Pliable titre={`Dictionnaire réel (${audit.colonnes.length})`}>
            <div className="space-y-3">
            {liveParTable.map(([table, cols]) => (
              <div
                key={table}
                className="overflow-hidden border border-bord shadow-sm"
              >
                <div className="border-b border-bord bg-surface2/60 px-3 py-2 text-sm font-bold text-fg">
                  {table}
                </div>
                <table className="w-full border-collapse text-sm">
                  <thead>
                    <tr className="border-b border-bord bg-surface2/40">
                      <th className={TH}>Colonne</th>
                      <th className={TH}>Type</th>
                      <th className={TH}>Clé</th>
                      <th className={TH}>Date modif</th>
                    </tr>
                  </thead>
                  <tbody>
                    {cols.map((c, i) => (
                      <tr key={i} className={`${TR} ${ROW_LIVE[statutLive(c)]}`}>
                        <td className={`${TD} font-medium text-fg`}>
                          <span className="inline-flex items-center gap-1">
                            {c.cle === "PRI" && <KeyRound className="h-3 w-3 text-amber-500" />}
                            {c.colonne}
                            {!c.nullable && (
                              <span className="rounded bg-fg/10 px-1 text-[10px] text-muted">NN</span>
                            )}
                          </span>
                        </td>
                        <td className={`${TD} font-mono text-xs text-muted`}>{c.type_sql}</td>
                        <td className={`${TD} text-xs text-muted`}>{c.cle || "—"}</td>
                        <td className={`${TD} font-mono text-[11px] text-muted`}>
                          {dateCourte(c.modifie_le)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ))}

            {/* Récap des différences sous toute la section dictionnaire. */}
            {recap ? (
              <div
                className={`border p-3 text-xs ${
                  recap.total === 0
                    ? "border-emerald-400/40 bg-emerald-500/10 text-emerald-700"
                    : "border-amber-400/40 bg-amber-500/10 text-amber-700"
                }`}
              >
                {recap.total === 0 ? (
                  "Aucune différence entre la connaissance et le réel."
                ) : (
                  <>
                    <span className="font-semibold">{recap.total} différence(s)</span> (＋
                    {recap.nouveaux} nouveau · ～{recap.modifies} modifié · −{recap.absents}{" "}
                    absent) sur {recap.entites.length} entité(s) :{" "}
                    <span className="font-medium">{recap.entites.join(", ")}</span>.
                  </>
                )}
              </div>
            ) : (
              <p className="text-xs text-muted italic">
                Documentez un bloc <code className="rounded bg-fg/10 px-1">dictionnaire</code>{" "}
                pour comparer connaissance ⟷ réel.
              </p>
            )}
            </div>
          </Pliable>
        )}

        {/* Historique des modifications de structure. */}
        {audit && (
          <Pliable
            titre={`Historique des modifications (${historique.length})`}
            icone={<History className="h-4 w-4 text-violet-500" />}
          >
            {historique.length === 0 ? (
              <p className="text-sm text-muted italic">
                Aucun changement de structure enregistré (un snapshot est gardé à chaque
                audit qui diffère du précédent).
              </p>
            ) : (
              <ol className="space-y-3">
                {historique.map((ev, i) => (
                  <li key={i} className="border-l-2 border-violet-400 pl-3">
                    <p className="font-mono text-[11px] text-muted">{ev.capture_le}</p>
                    <div className="mt-1 space-y-0.5 text-xs">
                      {ev.ajouts.map((a) => (
                        <p key={`a${a}`} className="text-emerald-600">+ {a}</p>
                      ))}
                      {ev.modifications.map((m) => (
                        <p key={`m${m}`} className="text-amber-600">~ {m}</p>
                      ))}
                      {ev.suppressions.map((s) => (
                        <p key={`s${s}`} className="text-rose-600">− {s}</p>
                      ))}
                    </div>
                  </li>
                ))}
              </ol>
            )}
          </Pliable>
        )}
      </div>
    </div>
  );
}

import { useEffect, useState } from "react";
import { AlertTriangle, RefreshCw, Users } from "lucide-react";

import { Badge, Button, Select } from "../../../components/ui";
import { Markdown } from "../../../components/Markdown";
import { useCompact } from "../../../lib/mode-client";
import { PageDiagramme, type DetailNoeud } from "../../../components/PageDiagramme";
import { ChoixMobile } from "../../../components/ChoixFeuille";
import type { CorpusPersonas, FichePersona } from "../../../types";
import { useCorpus } from "../../personas/useCorpus";
import { Bloc, Pile } from "./cadre";

// Le module **Persona** — les utilisateurs réels du produit géré.
//
// ## D'où viennent les personas
//
// D'une collecte terrain (`/solo-personas`), et **jamais** de ce que
// l'application sait faire : un persona tiré du code confirme le code. Ils sont
// ensuite réutilisés tels quels, sans retouche, pour juger l'existant
// (`/analyse-personas`).
//
// ## Ce que l'onglet trouve sans qu'on ait rien relancé
//
// L'agent lit d'abord `.solo/personas/` (ingéré), puis les rapports déjà
// présents dans le projet — `reports/*persona*.md`, le format de TMS et de SIGA.
// Les **analyses** sont les audits `.solo/audit/` qui citent les personas par
// leur code : la relation entre les deux onglets passe par ce code, `P1`…
//
// Solo ne complète rien : une fiche sans niveau de preuve n'en a pas.

/** Le badge de niveau de preuve : A = sourcé, C = surtout déduit. */
export function BadgePreuve({ preuve }: { preuve: string | null }) {
  if (!preuve) return null;
  const couleur = preuve === "A" ? "success" : preuve === "B" ? "warning" : "failure";
  return (
    <Badge color={couleur} size="sm" title="Niveau de preuve déclaré par le rapport">
      preuve {preuve}
    </Badge>
  );
}

/** D'où vient ce corpus — ingéré, ou trouvé tel quel dans le projet. */
function BadgeOrigine({ corpus }: { corpus: CorpusPersonas }) {
  return (
    <Badge
      color={corpus.origine === "connaissance" ? "indigo" : "gray"}
      size="sm"
      title={
        corpus.origine === "connaissance"
          ? "Ingéré depuis .solo/personas/"
          : "Trouvé dans le projet, lu par référence — pas copié"
      }
    >
      {corpus.chemin}
    </Badge>
  );
}

function SelecteurCorpus({
  corpus,
  courant,
  onChoisir,
}: {
  corpus: CorpusPersonas[];
  courant: CorpusPersonas;
  onChoisir: (chemin: string) => void;
}) {
  if (corpus.length < 2) return null;
  return (
    <Select
      className="w-auto max-w-64"
      sizing="sm"
      value={courant.chemin}
      onChange={(e) => onChoisir(e.target.value)}
    >
      {corpus.map((c) => (
        <option key={c.chemin} value={c.chemin}>
          {c.rapport.titre || c.chemin}
        </option>
      ))}
    </Select>
  );
}

export function BoutonSync({ sync, onClick }: { sync: boolean; onClick: () => void }) {
  // Aussi depuis le téléphone : c'est l'agent qui relit `.solo/` sur la machine.
  return (
    <Button color="light" size="sm" onClick={onClick} disabled={sync}>
      <RefreshCw className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
      Synchroniser
    </Button>
  );
}

function AucunPersona({ sync, onSync }: { sync: boolean; onSync: () => void }) {
  return (
    <Pile>
      <Bloc>
        <div className="flex flex-col items-center gap-2 py-8 text-center">
          <Users className="h-10 w-10 text-muted/50" />
          <p className="text-sm font-medium text-fg">Aucun persona pour ce projet</p>
          <p className="max-w-lg text-xs text-muted">
            Lance <code className="rounded bg-fg/10 px-1">/solo-personas</code> dans
            Claude Code : il collecte des données terrain en ligne et écrit{" "}
            <code className="rounded bg-fg/10 px-1">.solo/personas/&lt;corpus&gt;.md</code>.
            Un rapport déjà présent dans{" "}
            <code className="rounded bg-fg/10 px-1">reports/</code> (nom contenant
            « persona ») est trouvé sans rien relancer.
          </p>
          <BoutonSync sync={sync} onClick={onSync} />
        </div>
      </Bloc>
    </Pile>
  );
}

function detailDeFiche(f: FichePersona): DetailNoeud {
  return {
    id: f.code,
    titre: `${f.code} — ${f.nom}`,
    sousTitre: f.role,
    description: f.corps,
  };
}

/* ── Onglet « Personas » ─────────────────────────────────────────────────── */

export function PersonaFiches({ projetId }: { projetId: number }) {
  const { corpus, courant, setChoix, sync, synchroniser } = useCorpus(projetId);
  const [groupe, setGroupe] = useState("");
  const [detail, setDetail] = useState<DetailNoeud | null>(null);
  const mobile = useCompact();

  useEffect(() => {
    setGroupe("");
    setDetail(null);
  }, [courant?.chemin]);

  if (!corpus) return <Pile><p className="text-xs text-muted">Chargement…</p></Pile>;
  if (!courant) return <AucunPersona sync={sync} onSync={synchroniser} />;

  const fiches = courant.rapport.fiches;
  const groupes = [...new Set(fiches.map((f) => f.groupe).filter((g): g is string => !!g))];
  const visibles = groupe ? fiches.filter((f) => f.groupe === groupe) : fiches;

  return (
    <div className="h-full min-h-0">
      <PageDiagramme
        titre={
          <span className="flex items-center gap-2">
            <Users className="h-5 w-5 shrink-0 text-violet-500" />
            <span className="truncate">{courant.rapport.titre || "Personas"}</span>
          </span>
        }
        // Mobile : un seul bouton (le choix le plus précis), qui ouvre une
        // feuille ; l'origine du corpus y descend, sous les options.
        badges={mobile ? undefined : <BadgeOrigine corpus={courant} />}
        filtres={
          mobile ? (
            <ChoixMobile
              titre="Personas affichés"
              accent="violet"
              defaut={courant.rapport.titre || "Tous les personas"}
              groupes={[
                {
                  titre: "Corpus",
                  courant: courant.chemin,
                  options: corpus.map((c) => ({ valeur: c.chemin, libelle: c.rapport.titre || c.chemin })),
                  choisir: setChoix,
                },
                {
                  titre: "Groupe",
                  courant: groupe,
                  options: [
                    { valeur: "", libelle: "Tous les groupes" },
                    ...groupes.map((g) => ({ valeur: g, libelle: g })),
                  ],
                  choisir: setGroupe,
                },
              ]}
              pied={
                <>
                  Source : <code className="[overflow-wrap:anywhere]">{courant.chemin}</code>
                </>
              }
            />
          ) : (
          <div className="flex flex-nowrap items-center gap-2">
            <SelecteurCorpus corpus={corpus} courant={courant} onChoisir={setChoix} />
            {groupes.length > 0 && (
              <Select
                className="w-auto max-w-56"
                sizing="sm"
                value={groupe}
                onChange={(e) => setGroupe(e.target.value)}
              >
                <option value="">Tous les groupes</option>
                {groupes.map((g) => (
                  <option key={g} value={g}>
                    {g}
                  </option>
                ))}
              </Select>
            )}
          </div>
          )
        }
        actions={<BoutonSync sync={sync} onClick={synchroniser} />}
        description={courant.rapport.chapo || "Personas construits à partir d'une collecte terrain."}
        descriptionRepliee
        detail={detail}
        onFermerDetail={() => setDetail(null)}
      >
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {visibles.map((f) => {
            const actif = detail?.id === f.code;
            return (
              <button
                key={f.code}
                type="button"
                onClick={() => setDetail(actif ? null : detailDeFiche(f))}
                className={`arrondi flex flex-col gap-1.5 rounded-xl border bg-surface p-3 text-left transition hover:border-fg/40 ${
                  actif ? "border-violet-500 ring-2 ring-violet-500/30" : "border-bord"
                }`}
              >
                <div className="flex items-center gap-2">
                  <Badge color="purple" size="sm">
                    {f.code}
                  </Badge>
                  <span className="truncate text-sm font-semibold text-fg">{f.nom}</span>
                  <span className="ml-auto">
                    <BadgePreuve preuve={f.preuve} />
                  </span>
                </div>
                {f.role && <p className="text-xs text-muted">{f.role}</p>}
                {f.resume && <p className="line-clamp-3 text-xs text-fg">{f.resume}</p>}
                {f.note && (
                  <p className="flex items-center gap-1 text-[11px] text-amber-600 dark:text-amber-300">
                    <AlertTriangle className="h-3 w-3 shrink-0" />
                    {f.note}
                  </p>
                )}
              </button>
            );
          })}
        </div>
      </PageDiagramme>
    </div>
  );
}

/* ── Onglet « Couverture » ───────────────────────────────────────────────── */

export function PersonaCouverture({ projetId }: { projetId: number }) {
  const { corpus, courant, setChoix, sync, synchroniser } = useCorpus(projetId);

  if (!corpus) return <Pile><p className="text-xs text-muted">Chargement…</p></Pile>;
  if (!courant) return <AucunPersona sync={sync} onSync={synchroniser} />;

  const fiches = courant.rapport.fiches;
  const parPreuve = new Map<string, number>();
  for (const f of fiches) {
    const p = f.preuve ?? "non déclarée";
    parPreuve.set(p, (parPreuve.get(p) ?? 0) + 1);
  }
  const aValider = fiches
    .map((f) => ({
      f,
      champ: f.champs.find((c) => c.cle.toLowerCase().startsWith("à valider")),
    }))
    .filter((x) => x.champ || x.f.note);

  return (
    <Pile>
      <Bloc>
        <div className="flex flex-wrap items-center gap-2">
          <h4 className="text-sm font-semibold text-fg">
            {courant.rapport.titre || "Personas"}
          </h4>
          <BadgeOrigine corpus={courant} />
          <span className="ml-auto flex items-center gap-2">
            <SelecteurCorpus corpus={corpus} courant={courant} onChoisir={setChoix} />
            <BoutonSync sync={sync} onClick={synchroniser} />
          </span>
        </div>
        <div className="mt-3 flex flex-wrap gap-4 text-sm">
          <span>
            <strong>{fiches.length}</strong> persona{fiches.length > 1 ? "s" : ""}
          </span>
          {[...parPreuve.entries()].sort().map(([p, n]) => (
            <span key={p} className="text-muted">
              preuve <strong className="text-fg">{p}</strong> : {n}
            </span>
          ))}
        </div>
      </Bloc>

      {aValider.length > 0 && (
        <Bloc>
          <h4 className="mb-2 text-sm font-semibold text-fg">À valider sur le terrain</h4>
          <ul className="space-y-1.5 text-xs">
            {aValider.map(({ f, champ }) => (
              <li key={f.code} className="flex gap-2">
                <Badge color="purple" size="sm">
                  {f.code}
                </Badge>
                <span className="min-w-0 flex-1 text-fg">
                  {champ?.valeur ?? f.note}
                </span>
              </li>
            ))}
          </ul>
        </Bloc>
      )}

      {courant.rapport.sections.map((s) => (
        <Bloc key={s.titre}>
          <h4 className="mb-2 text-sm font-semibold text-fg">{s.titre}</h4>
          <div className="text-sm text-fg">
            <Markdown>{s.corps}</Markdown>
          </div>
        </Bloc>
      ))}
    </Pile>
  );
}

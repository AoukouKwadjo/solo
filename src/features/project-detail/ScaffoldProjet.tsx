import { useMemo } from "react";
import {
  Boxes,
  Database,
  Folder,
  FolderPlus,
  Hammer,
  Laptop,
  Package,
  Play,
  Server,
  Settings2,
  TerminalSquare,
  Wrench,
  type LucideIcon,
} from "lucide-react";

import { Button } from "../../components/ui";
import { Pliable } from "../../components/Pliable";
import { BoutonExecution } from "./TerminalExecution";
import type { NoeudConnaissance } from "../connaissance/RenduElement";
import { PASTILLE, parseEtapes, useExecution, type Statut } from "./ScriptsProjet";
import {
  POSTE,
  RACINE,
  SERVEUR_BD,
  TYPES_CONNUS,
  decrire,
  emplacements,
  type EtapeDecrite,
  type TypeScaffold,
} from "./scaffold";

/** Une couleur par nature d'étape. Classes écrites en entier : Tailwind ne
 *  voit pas une classe fabriquée par concaténation. */
const STYLE: Record<
  TypeScaffold,
  { libelle: string; icone: LucideIcon; pastille: string; lisere: string; chip: string }
> = {
  outil: {
    libelle: "Outil requis",
    icone: Wrench,
    pastille: "bg-sky-500",
    lisere: "border-l-sky-500",
    chip: "bg-sky-500/10 text-sky-700 dark:text-sky-300",
  },
  projet: {
    libelle: "Projet",
    icone: Boxes,
    pastille: "bg-indigo-500",
    lisere: "border-l-indigo-500",
    chip: "bg-indigo-500/10 text-indigo-700 dark:text-indigo-300",
  },
  dossier: {
    libelle: "Dossier",
    icone: FolderPlus,
    pastille: "bg-emerald-500",
    lisere: "border-l-emerald-500",
    chip: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
  },
  dependance: {
    libelle: "Dépendance",
    icone: Package,
    pastille: "bg-violet-500",
    lisere: "border-l-violet-500",
    chip: "bg-violet-500/10 text-violet-700 dark:text-violet-300",
  },
  config: {
    libelle: "Configuration",
    icone: Settings2,
    pastille: "bg-amber-500",
    lisere: "border-l-amber-500",
    chip: "bg-amber-500/10 text-amber-700 dark:text-amber-300",
  },
  base: {
    libelle: "Base de données",
    icone: Database,
    pastille: "bg-rose-500",
    lisere: "border-l-rose-500",
    chip: "bg-rose-500/10 text-rose-700 dark:text-rose-300",
  },
  autre: {
    libelle: "Commande",
    icone: TerminalSquare,
    pastille: "bg-slate-500",
    lisere: "border-l-slate-500",
    chip: "bg-slate-500/10 text-slate-700 dark:text-slate-300",
  },
};

const ETAT_EXECUTION: Partial<Record<Statut, string>> = {
  verif: "vérification…",
  actif: "déjà en place",
  lance: "lancé",
  erreur: "échec",
};

/** Section « Scaffold » de l'onglet Lancement : ce que la création d'un projet
 *  de ce type met en place — quoi, où, pourquoi — depuis `script/scaffold.md`
 *  (ou `script/cli.md`, son ancien nom). Les étapes se lancent comme celles des
 *  autres scripts (`useExecution`). */
export function ScaffoldProjet({
  projet,
  scaffold,
}: {
  projet: { id: number; chemin: string };
  scaffold: NoeudConnaissance[];
}) {
  const noeud = scaffold.find((n) => parseEtapes(n).length > 0) ?? scaffold[0];
  const etapes = useMemo(() => (noeud ? parseEtapes(noeud) : []), [noeud]);
  const decrites = useMemo(() => etapes.map(decrire), [etapes]);
  const { statuts, sessions, enCours, lancerSequence, lancerEtape } = useExecution(
    "Scaffold",
    projet.chemin,
    projet.id,
  );
  const ancienNom = noeud?.type_code === "script-cli";

  return (
    <Pliable
      icone={
        <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-indigo-500/10 text-indigo-600 dark:text-indigo-300">
          <Hammer className="h-4 w-4" />
        </span>
      }
      titre="Scaffold"
      badges={
        <>
          <span className="text-[11px] text-muted">
            {decrites.length} étape{decrites.length > 1 ? "s" : ""}
          </span>
          {ancienNom && (
            <span
              className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300"
              title="Relance /solo-lancement : il l'écrira dans .solo/script/scaffold.md"
            >
              lu dans cli.md, l'ancien nom
            </span>
          )}
        </>
      }
      actions={
        decrites.length > 0 && (
          <>
            <Button
              color="dark"
              size="xs"
              disabled={enCours}
              onClick={() => void lancerSequence(etapes)}
            >
              <Play className="mr-1 h-3.5 w-3.5" />
              {enCours ? "En cours…" : "Lancer la séquence"}
            </Button>
            <BoutonExecution projetId={projet.id} />
          </>
        )
      }
    >
      {decrites.length === 0 ? (
        <p className="text-xs text-muted italic">
          Aucun scaffold déclaré. <code>/solo-lancement</code> l'écrit dans{" "}
          <code>.solo/script/scaffold.md</code>.
        </p>
      ) : (
        <div className="space-y-4">
          <p className="text-xs text-muted">
            Ce que la création d'un projet de ce type met en place : quoi, où, et pourquoi.
          </p>
          <Indicateurs etapes={decrites} />
          <Pliable
            icone={<Folder className="h-4 w-4 text-muted" />}
            titre="Où ça atterrit"
            className="bg-surface!"
          >
            <Emplacements etapes={decrites} />
          </Pliable>
          {/* Replié d'abord : la succession des commandes est le détail, ce
              qui est créé et où, l'essentiel. */}
          <Pliable
            icone={<TerminalSquare className="h-4 w-4 text-muted" />}
            titre="Étapes"
            badges={<span className="text-[11px] text-muted">{decrites.length}</span>}
            defautOuvert={false}
            className="bg-surface!"
          >
            <Frise
              etapes={decrites}
              statuts={statuts}
              sessions={sessions}
              enCours={enCours}
              projetId={projet.id}
              onLancer={lancerEtape}
            />
          </Pliable>
        </div>
      )}
    </Pliable>
  );
}

/* ── Les compteurs par nature, et la barre qui les montre ensemble ────────── */

function Indicateurs({ etapes }: { etapes: EtapeDecrite[] }) {
  const types = [...TYPES_CONNUS, "autre" as const].filter((t) =>
    etapes.some((e) => e.type === t),
  );
  const compte = (t: TypeScaffold) => etapes.filter((e) => e.type === t).length;
  const deduits = etapes.some((e) => e.deduit.type || e.deduit.cree);

  return (
    <div className="space-y-2">
      <div className="flex h-2.5 overflow-hidden rounded-full bg-fg/5">
        {types.map((t) => (
          <div
            key={t}
            className={STYLE[t].pastille}
            // Largeur proportionnelle : la seule valeur qui ne peut pas être une classe.
            style={{ width: `${(compte(t) / etapes.length) * 100}%` }}
            title={`${STYLE[t].libelle} : ${compte(t)}`}
          />
        ))}
      </div>
      <div className="flex flex-wrap gap-2">
        <span className="rounded-full bg-fg/5 px-2.5 py-1 text-xs font-medium text-fg">
          {etapes.length} étape{etapes.length > 1 ? "s" : ""}
        </span>
        {types.map((t) => {
          const Icone = STYLE[t].icone;
          return (
            <span
              key={t}
              className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium ${STYLE[t].chip}`}
            >
              <Icone className="h-3.5 w-3.5" />
              {compte(t)} · {STYLE[t].libelle}
            </span>
          );
        })}
      </div>
      {deduits && (
        <p className="text-[11px] text-muted">
          <em>En italique</em> : lu dans la commande, faute d'être déclaré.{" "}
          <code>/solo-lancement</code> peut déclarer <code>type</code>, <code>cree</code>,{" "}
          <code>ou</code> et <code>pourquoi</code>.
        </p>
      )}
    </div>
  );
}

/* ── Où ça atterrit ────────────────────────────────────────────────────────── */

function iconeLieu(ou: string): LucideIcon {
  if (ou === POSTE) return Laptop;
  if (ou === SERVEUR_BD) return Database;
  if (ou === RACINE || ou.endsWith("/")) return Folder;
  return Server;
}

function Emplacements({ etapes }: { etapes: EtapeDecrite[] }) {
  const lieux = emplacements(etapes);
  return (
    <section>
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-3">
        {lieux.map(({ ou, etapes: es }) => {
          const Icone = iconeLieu(ou);
          return (
            <div key={ou} className="rounded-lg border border-bord bg-surface2 p-3">
              <p className="flex items-center gap-1.5 text-sm font-medium text-fg">
                <Icone className="h-4 w-4 text-muted" />
                <span className="truncate font-mono text-[13px]">{ou}</span>
                <span className="ml-auto text-[11px] text-muted">{es.length}</span>
              </p>
              <ul className="mt-2 space-y-1">
                {es.map((e) => (
                  <li key={e.etape.code} className="flex items-start gap-2 text-xs">
                    <span className={`mt-1 h-2 w-2 shrink-0 rounded-full ${STYLE[e.type].pastille}`} />
                    <span className={`min-w-0 ${e.cree && !e.deduit.cree ? "text-fg" : "text-muted italic"}`}>
                      {e.cree ?? e.etape.label}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          );
        })}
      </div>
    </section>
  );
}

/* ── La frise des étapes ───────────────────────────────────────────────────── */

function Frise({
  etapes,
  statuts,
  sessions,
  enCours,
  projetId,
  onLancer,
}: {
  etapes: EtapeDecrite[];
  statuts: Record<string, Statut>;
  sessions: Record<string, number>;
  enCours: boolean;
  projetId: number;
  onLancer: (e: EtapeDecrite["etape"]) => void;
}) {
  return (
    <section>
      <ol>
        {etapes.map((d, i) => {
          const st = STYLE[d.type];
          const statut = statuts[d.etape.code] ?? "idle";
          const derniere = i === etapes.length - 1;
          return (
            <li key={d.etape.code} className="flex gap-3">
              <div className="flex flex-col items-center">
                <span
                  className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-semibold text-white ${st.pastille}`}
                >
                  {i + 1}
                </span>
                {!derniere && <span className="w-px flex-1 bg-bord" />}
              </div>
              <div
                className={`mb-3 min-w-0 flex-1 rounded-lg border border-l-4 border-bord bg-surface ${st.lisere} p-3`}
              >
                <div className="flex flex-wrap items-center gap-2">
                  <p className="min-w-0 flex-1 text-sm font-medium text-fg max-md:basis-full">{d.etape.label}</p>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${st.chip} ${d.deduit.type ? "italic" : ""}`}
                  >
                    {st.libelle}
                  </span>
                  {d.etape.check && (
                    <span
                      className="rounded-full bg-fg/5 px-2 py-0.5 text-[11px] text-muted"
                      title={`Sautée si « ${d.etape.check.cmd} » répond`}
                    >
                      pré-check
                    </span>
                  )}
                  <span className="flex items-center gap-1.5 text-[11px] text-muted">
                    <span className={`h-2.5 w-2.5 rounded-full ${PASTILLE[statut]}`} />
                    {ETAT_EXECUTION[statut]}
                  </span>
                  <Button color="light" size="xs" disabled={enCours} onClick={() => onLancer(d.etape)}>
                    Lancer
                  </Button>
                  <BoutonExecution projetId={projetId} session={sessions[d.etape.code]} />
                </div>

                <dl className="mt-2 grid gap-x-4 gap-y-1 text-xs sm:grid-cols-[auto_1fr]">
                  {d.cree && (
                    <>
                      <dt className="text-muted">Crée</dt>
                      <dd className={d.deduit.cree ? "text-muted italic" : "text-fg"}>{d.cree}</dd>
                    </>
                  )}
                  <dt className="text-muted">Où</dt>
                  <dd>
                    <span
                      className={`rounded bg-fg/5 px-1.5 py-0.5 font-mono text-[11px] ${d.deduit.ou ? "text-muted italic" : "text-fg"}`}
                    >
                      {d.ou}
                    </span>
                  </dd>
                  {d.pourquoi && (
                    <>
                      <dt className="text-muted">Pourquoi</dt>
                      <dd className="text-fg">{d.pourquoi}</dd>
                    </>
                  )}
                </dl>

                <code
                  className="mt-2 block truncate rounded bg-fg/5 px-2 py-1 text-[11px] text-muted"
                  title={d.etape.cmd}
                >
                  {d.etape.cmd}
                </code>
              </div>
            </li>
          );
        })}
      </ol>
    </section>
  );
}

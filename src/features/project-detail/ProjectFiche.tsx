import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowRight,
  Ban,
  CheckCircle2,
  ChevronDown,
  Compass,
  Cpu,
  Gauge,
  History,
  Layers,
  Lightbulb,
  ListChecks,
  Map as MapIcon,
  PackagePlus,
  Scale,
  ScrollText,
  Target,
  Terminal,
  Undo2,
  Users,
  UsersRound,
} from "lucide-react";

import { Badge, Select } from "../../components/ui";
import { Markdown } from "../../components/Markdown";
import { Pliable } from "../../components/Pliable";
import { connaissanceApi, ficheApi, MiseEnFile, personasApi, sollicitationsApi } from "../../lib/bridge-api";
import { construireArbre } from "../connaissance/arbre";
import { RenduElement, type NoeudConnaissance } from "../connaissance/RenduElement";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import { useRevision } from "../../stores/connaissance";
import type { ElementConnaissance, EtatSquelette, NoeudVersion, VersionFiche } from "../../types";
import { Bloc, Pile } from "../modules/onglets/cadre";
import { TechnologiesProjet } from "./TechnologiesProjet";
import { noeudsScripts } from "./ScriptsProjet";
import { BoutonMajGabarits } from "./MajGabarits";
import { BoutonSynchroniser } from "./Synchroniser";
import { BoutonCrayon, ContexteEditionFiche, EditeurSource, useExtrait, type EditionFiche } from "./EditionFiche";
import type { Portee } from "./edition-fiche";
import { decomposer, sansMarkdown, type EtatModule, type FicheDecomposee, type ModuleFiche } from "./fiche";
import { ETAT_LABEL, couleurIcone, glypheType } from "../projects/projet-ui";

interface Props {
  projetId: number;
  /** Absent hors du module Projet (ancienne fenêtre « fiche ») : les mentions
   *  restent, sans leur bouton. */
  onNaviguer?: (module: string, onglet: string) => void;
}

/* ── Couleurs ────────────────────────────────────────────────────────────── */

/** État d'un module : couleur toujours accompagnée de son libellé. */
const ETAT_MODULE: Record<EtatModule, { libelle: string; plein: string; liseré: string; badge: "success" | "warning" | "info" | "gray" | "purple" }> = {
  fait: { libelle: "fait", plein: "bg-emerald-500", liseré: "border-l-emerald-500", badge: "success" },
  partiel: { libelle: "partiel", plein: "bg-amber-400", liseré: "border-l-amber-400", badge: "warning" },
  prevu: { libelle: "prévu", plein: "bg-sky-500", liseré: "border-l-sky-500", badge: "info" },
  abandonne: { libelle: "abandonné", plein: "bg-slate-400", liseré: "border-l-slate-400", badge: "gray" },
  autre: { libelle: "autre", plein: "bg-violet-400", liseré: "border-l-violet-400", badge: "purple" },
};
const ORDRE_ETATS: EtatModule[] = ["fait", "partiel", "prevu", "abandonne", "autre"];

/* ── Outils ──────────────────────────────────────────────────────────────── */

function objet(v: unknown): Record<string, unknown> {
  return v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : {};
}

function texte(v: unknown): string {
  return typeof v === "string" ? v.trim() : "";
}

function dateVersion(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("fr-FR", { dateStyle: "medium", timeStyle: "short" });
}

/** Une version passée se rend comme la connaissance actuelle : même forme,
 *  identifiants négatifs qui ne croisent jamais ceux de la base. */
function versNoeud(v: { props: unknown; corps: string; enfants: NoeudVersion[] }): NoeudConnaissance {
  let id = 0;
  const conv = (
    t: string,
    cle: string | null,
    n: { props: unknown; corps: string; enfants: NoeudVersion[] },
  ): NoeudConnaissance => ({
    id: --id,
    type_code: t,
    cle,
    props: objet(n.props),
    corps: n.corps,
    enfants: n.enfants.map((e) => conv(e.type_code, e.cle, e)),
  });
  return conv("fiche", "fiche", v);
}

/* ── La page ─────────────────────────────────────────────────────────────── */

/** **La fiche du projet** — sa vitrine.
 *
 *  L'élément `fiche` ingéré est **décomposé** (`fiche.ts`) puis mis en scène
 *  sur le patron de Persona › Analyses, en sections repliables : problème et
 *  public côte à côte, périmètre, modules colorés par état, décisions en frise.
 *
 *  Règle : ce qu'une autre page présente déjà n'est pas redit — il en reste
 *  une mention et le bouton qui y mène (« Ailleurs dans Solo »).
 *
 *  Les versions sont les synchronisations qui ont changé `fiche.md`. En choisir
 *  une ancienne ne réécrit rien ; les mentions décrivent toujours le présent. */
export function ProjectFiche({ projetId, onNaviguer }: Props) {
  const projet = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  const notifier = useNotificationsStore((s) => s.notifier);
  const revision = useRevision(projetId);

  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [versions, setVersions] = useState<VersionFiche[]>([]);
  const [nbPersonas, setNbPersonas] = useState(0);
  const [nbQuestions, setNbQuestions] = useState(0);
  // `null` = la version actuelle, celle de la connaissance en base.
  const [numero, setNumero] = useState<number | null>(null);
  const [squelette, setSquelette] = useState<EtatSquelette | null>(null);
  const [enCours, setEnCours] = useState(false);
  const [editionBandeau, setEditionBandeau] = useState<Portee | null>(null);

  const chemin = projet?.chemin;

  const charger = useCallback(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
    // Versions et mentions : un échec (agent plus ancien que la fenêtre…) ne
    // doit pas vider la fiche.
    connaissanceApi
      .versionsFiche(projetId)
      .then(setVersions)
      .catch(() => setVersions([]));
    personasApi
      .lister(projetId)
      .then((c) => setNbPersonas(c.reduce((n, x) => n + x.rapport.fiches.length, 0)))
      .catch(() => setNbPersonas(0));
    sollicitationsApi
      .lister(projetId, "ouverte")
      .then((q) => setNbQuestions(q.length))
      .catch(() => setNbQuestions(0));
    // `revision` : une synchro faite depuis n'importe quel onglet recharge la fiche.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [projetId, notifier, revision]);

  useEffect(() => {
    charger();
  }, [charger]);

  useEffect(() => {
    if (!chemin) return;
    connaissanceApi
      .etatSquelette(chemin)
      .then(setSquelette)
      .catch(() => setSquelette(null));
  }, [chemin]);

  const arbre = useMemo(() => construireArbre(elements), [elements]);
  const ficheActuelle = useMemo(() => arbre.find((n) => n.type_code === "fiche"), [arbre]);
  const techNode = useMemo(() => arbre.find((n) => n.type_code === "stack-technologie"), [arbre]);
  const nbScripts = useMemo(() => noeudsScripts(arbre).length, [arbre]);
  const ideations = useMemo(
    () =>
      [
        ...new Set(
          arbre
            .filter((n) => n.type_code === "idee" || n.type_code.startsWith("idee-"))
            .map((n) => texte(n.props.ideation))
            .filter(Boolean),
        ),
      ].sort(),
    [arbre],
  );

  const versionChoisie =
    numero == null ? undefined : versions.find((v) => v.numero === numero && !v.actuelle);
  const fiche = versionChoisie ? versNoeud(versionChoisie) : ficheActuelle;
  const d = useMemo(
    () => (fiche ? decomposer(fiche, projet?.nom ?? "") : null),
    [fiche, projet?.nom],
  );

  // Chaque section se modifie dans sa source — sur la fiche actuelle seulement :
  // une ancienne version se regarde, elle ne se réécrit pas.
  const edition: EditionFiche = {
    texte: versionChoisie ? null : (versions.find((v) => v.actuelle)?.texte ?? null),
    enregistrer: async (nouveau) => {
      const base = versions.find((v) => v.actuelle)?.texte ?? "";
      try {
        await ficheApi.ecrire(projetId, nouveau, base);
        notifier("Fiche enregistrée dans .solo/fiche.md.", "succes");
        charger();
      } catch (e) {
        // « Proposé à ta machine » : un message passager, et l'éditeur se ferme.
        notifier(String(e), "erreur");
        if (!(e instanceof MiseEnFile)) throw e;
      }
    },
  };

  if (!projet) {
    return <p className="p-6 text-sm text-muted">Ce projet n'existe plus.</p>;
  }

  // Crée le dossier `.solo` ou `.claude` manquant puis (pour `.solo`) réingère.
  const initialiser = (cible: "solo" | "claude") => {
    if (!chemin) return;
    setEnCours(true);
    connaissanceApi
      .genererSquelette(
        { nom: projet.nom, chemin, type: projet.type, description: projet.description, commandes: [] },
        cible,
      )
      .then(() => connaissanceApi.etatSquelette(chemin).then(setSquelette))
      .then(() => (cible === "solo" ? connaissanceApi.ingererProjet(projetId) : 0))
      .then(() => notifier(`.${cible}/ initialisé.`, "succes"))
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setEnCours(false));
  };

  const categories = Array.isArray(fiche?.props.categorie)
    ? (fiche?.props.categorie as unknown[]).map(String)
    : texte(fiche?.props.categorie)
        .split(",")
        .map((c) => c.trim())
        .filter(Boolean);

  /* ── Les mentions : ce que d'autres pages présentent ── */
  const mentions: MentionProps[] = [];
  // Les séquences se lancent — depuis le téléphone aussi, par la file.
  if (nbScripts > 0)
    mentions.push({
      icone: Terminal,
      couleur: "text-emerald-500",
      texte: `${nbScripts} séquence${nbScripts > 1 ? "s" : ""} de lancement`,
      cta: "Lancement",
      aller: () => onNaviguer?.("projet", "lancement"),
    });
  if (nbQuestions > 0)
    mentions.push({
      icone: ListChecks,
      couleur: "text-amber-500",
      texte: `${nbQuestions} question${nbQuestions > 1 ? "s" : ""} ouverte${nbQuestions > 1 ? "s" : ""}`,
      cta: "Questions",
      aller: () => onNaviguer?.("projet", "questions"),
    });
  if (ideations.length > 0)
    mentions.push({
      icone: Lightbulb,
      couleur: "text-yellow-500",
      texte: `${ideations.length} idéation${ideations.length > 1 ? "s" : ""}`,
      infobulle: ideations.join(", "),
      cta: "Idéation",
      aller: () => onNaviguer?.("ideation", "mindmap"),
    });
  if (nbPersonas > 0)
    mentions.push({
      icone: Users,
      couleur: "text-violet-500",
      texte: `${nbPersonas} persona${nbPersonas > 1 ? "s" : ""}`,
      cta: "Persona",
      aller: () => onNaviguer?.("persona", "personas"),
    });

  return (
    <ContexteEditionFiche.Provider value={edition}>
    <Pile>
      {/* ── Bandeau ─────────────────────────────────────────────────────── */}
      <section className="relative overflow-hidden rounded-xl border border-bord bg-white p-4 text-fg shadow-lg sm:p-6 dark:bg-surface">
        <div className="pointer-events-none absolute -top-16 -right-16 h-56 w-56 rounded-full bg-indigo-500/10 blur-3xl" />
        <div className="pointer-events-none absolute -bottom-20 left-1/3 h-48 w-48 rounded-full bg-violet-500/10 blur-3xl" />

        <div className="relative flex flex-wrap items-start gap-4 sm:gap-5">
          <div className="h-14 w-14 shrink-0 sm:h-20 sm:w-20 overflow-hidden rounded-2xl shadow-xl ring-4 ring-indigo-500/15">
            {projet.image ? (
              <img src={projet.image} alt={projet.nom} className="h-full w-full object-cover" />
            ) : (
              <span
                className={`flex h-full w-full items-center justify-center bg-linear-to-br ${couleurIcone(
                  projet.type,
                )} text-2xl font-semibold sm:text-3xl`}
              >
                {glypheType(projet.type)}
              </span>
            )}
          </div>

          {/* `min-w-56` : sur un écran étroit, ce sont les boutons qui passent à
              la ligne, pas le titre qui se réduit à un mot par ligne. */}
          <div className="min-w-56 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-2xl font-bold tracking-tight [overflow-wrap:anywhere] uppercase sm:text-3xl">{d?.nom || projet.nom}</h1>
              <span className="rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-xs font-semibold text-emerald-700 dark:text-emerald-300">
                {ETAT_LABEL[projet.etat]}
              </span>
              {projet.type && (
                <span className="rounded-full bg-violet-500/15 px-2.5 py-0.5 text-xs font-medium text-violet-700 dark:text-violet-300">{projet.type}</span>
              )}
              {categories.map((c) => (
                <span key={c} className="rounded-full border border-bord px-2 py-0.5 text-[11px] text-muted">
                  {c}
                </span>
              ))}
            </div>
            {d?.promesse && (
              <p className="mt-2 text-lg leading-snug font-semibold sm:text-xl text-[#3f6fb5] dark:text-sky-300">{d.promesse}</p>
            )}
            <p className="mt-1.5 max-w-3xl text-sm leading-relaxed text-muted">
              {d?.description ||
                projet.description ||
                "Aucune description. Lance /solo-fiche dans Claude Code, puis « Synchroniser »."}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {squelette != null && !squelette.solo && (
              <BoutonInit libelle=".solo" onClick={() => initialiser("solo")} disabled={enCours} />
            )}
            {squelette != null && !squelette.claude && (
              <BoutonInit libelle=".claude" onClick={() => initialiser("claude")} disabled={enCours} />
            )}
            <SelecteurVersion versions={versions} numero={numero} onChoisir={setNumero} />
            {edition.texte !== null && (
              <>
                <BoutonCrayon
                  actif={editionBandeau === "entete"}
                  titre="Modifier l'en-tête (description, promesse, titre)"
                  onClick={() => setEditionBandeau((x) => (x === "entete" ? null : "entete"))}
                />
                <button
                  type="button"
                  onClick={() => setEditionBandeau((x) => (x === "tout" ? null : "tout"))}
                  className={`rounded px-2 py-1 font-mono text-[11px] text-muted hover:bg-fg/10 hover:text-fg ${editionBandeau === "tout" ? "bg-indigo-500/15 text-indigo-600" : ""}`}
                  title="Modifier toute la source de .solo/fiche.md"
                >
                  {"</>"}
                </button>
              </>
            )}
            {squelette?.claude && <BoutonMajGabarits projetId={projetId} nom={projet.nom} />}
            <BoutonSynchroniser
              projetId={projetId}
              portee="projet"
              titre="Relit tout .solo/ : la fiche, et ce que les mentions comptent"
            />
          </div>
        </div>

        {editionBandeau && <BandeauSource portee={editionBandeau} onFin={() => setEditionBandeau(null)} />}

        {versionChoisie && (
          <div className="relative mt-4 flex flex-wrap items-center gap-2 rounded-lg bg-amber-400/90 px-3 py-1.5 text-xs font-medium text-amber-950">
            <History className="h-3.5 w-3.5" />
            Version {versionChoisie.numero} du {dateVersion(versionChoisie.recue_le)} — ce n&apos;est pas la
            fiche actuelle, rien n&apos;est réécrit en la regardant.
            <button
              type="button"
              onClick={() => setNumero(null)}
              className="ml-auto inline-flex items-center gap-1 underline-offset-2 hover:underline"
            >
              <Undo2 className="h-3.5 w-3.5" />
              Revenir à l&apos;actuelle
            </button>
          </div>
        )}
      </section>

      {mentions.length > 0 && (
        <Section icone={<Compass className="h-4 w-4 text-[#3f6fb5]" />} titre="Ailleurs dans Solo">
          <div className="flex flex-wrap items-center gap-2">
            {mentions.map((m) => (
              <Mention key={m.cta} {...m} navigable={onNaviguer != null} />
            ))}
          </div>
        </Section>
      )}

      {!d ? (
        <Bloc>
          <AucuneFiche />
        </Bloc>
      ) : (
        <CorpsFiche d={d} chemin={projet.chemin} onNaviguer={onNaviguer} />
      )}

      {/* Aucune autre page ne montre la stack du projet : elle garde sa place ici. */}
      {techNode && (
        <Section icone={<Cpu className="h-4 w-4 text-orange-500" />} titre="Technologies">
          <TechnologiesProjet node={techNode} />
        </Section>
      )}
    </Pile>
    </ContexteEditionFiche.Provider>
  );
}

/* ── Le corps : la fiche décomposée ──────────────────────────────────────── */

function CorpsFiche({
  d,
  chemin,
  onNaviguer,
}: {
  d: FicheDecomposee;
  chemin: string;
  onNaviguer?: (module: string, onglet: string) => void;
}) {
  return (
    <>
      {(d.probleme || d.douleurs.length > 0 || d.publics.length > 0) && (
        <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
          {(d.probleme || d.douleurs.length > 0) && (
            <Section
              icone={<Target className="h-4 w-4 text-rose-500" />}
              titre="Le problème résolu"
              portees={[{ types: ["probleme"] }, { types: ["analyse", "narratif"] }]}
            >
              {d.probleme && (
                <div className="border-l-4 border-rose-400 pl-3 text-sm text-fg">
                  <Markdown>{d.probleme}</Markdown>
                </div>
              )}
              {d.douleurs.length > 0 && (
                <ul className="mt-3 space-y-1.5">
                  {d.douleurs.map((x, i) => (
                    <li
                      key={i}
                      className="flex gap-2 rounded-lg bg-rose-500/10 px-2.5 py-1.5 text-xs text-rose-900 dark:text-rose-100"
                    >
                      <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-rose-500" />
                      <span className="min-w-0 [&_p]:my-0">
                        <Markdown>{x}</Markdown>
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </Section>
          )}
          {d.publics.length > 0 && (
            <Section
              icone={<UsersRound className="h-4 w-4 text-violet-500" />}
              titre={`Pour qui (${d.publics.length})`}
              portees={[{ types: ["public"] }, { types: ["analyse", "narratif"] }]}
            >
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                {d.publics.map((p, i) => (
                  <div
                    key={`${p.nom}-${i}`}
                    className="flex flex-col gap-1 rounded-lg border border-violet-400/40 bg-violet-500/5 p-2.5"
                  >
                    <div className="flex items-center gap-1.5">
                      {p.persona && (
                        <button
                          type="button"
                          disabled={!onNaviguer}
                          onClick={() => onNaviguer?.("persona", "personas")}
                          title="Voir les personas"
                          className="rounded bg-violet-500/20 px-1.5 text-[11px] font-semibold text-violet-700 enabled:hover:bg-violet-500/30 dark:text-violet-300"
                        >
                          {p.persona}
                        </button>
                      )}
                      <span className="truncate text-sm font-semibold text-fg">{p.nom}</span>
                    </div>
                    {p.besoin && <p className="text-xs text-muted">{sansMarkdown(p.besoin)}</p>}
                  </div>
                ))}
              </div>
            </Section>
          )}
        </div>
      )}

      {(d.dans.length > 0 || d.hors.length > 0) && (
        <Section
          icone={<Layers className="h-4 w-4 text-teal-500" />}
          titre="Périmètre"
          portees={[{ types: ["perimetre"] }, { types: ["analyse", "narratif"] }]}
        >
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            <ListePerimetre
              titre="Ce qu'il fait"
              items={d.dans}
              icone={<CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-500" />}
              classe="bg-emerald-500/5 border-emerald-400/40"
            />
            <ListePerimetre
              titre="Ce qu'il ne fait pas"
              items={d.hors}
              icone={<Ban className="mt-0.5 h-4 w-4 shrink-0 text-slate-400" />}
              classe="bg-fg/[0.03] border-bord"
            />
          </div>
        </Section>
      )}

      {d.modules.length > 0 && <Modules modules={d.modules} />}

      {d.cartes.length > 0 && (
        <Section
          icone={<MapIcon className="h-4 w-4 text-sky-500" />}
          titre="Carte fonctionnelle"
          portees={[{ types: ["diagramme", "flux"] }]}
        >
          <div className="space-y-4">
            {d.cartes.map((b) => (
              <RenduElement key={b.id} noeud={b} cwd={chemin} />
            ))}
          </div>
        </Section>
      )}

      {d.decisions.length > 0 && (
        <Section
          icone={<Scale className="h-4 w-4 text-indigo-500" />}
          titre={`Décisions structurantes (${d.decisions.length})`}
          portees={[{ types: ["decision"] }]}
        >
          <ol className="relative ml-3 space-y-4 border-l-2 border-indigo-400/40 pl-5">
            {d.decisions.map((x, i) => (
              <li key={i} className="relative">
                <span className="absolute top-0 -left-[31px] flex h-6 w-6 items-center justify-center rounded-full bg-indigo-500 text-[11px] font-bold text-white ring-4 ring-surface">
                  {i + 1}
                </span>
                <div className="flex flex-wrap items-center gap-2">
                  <h5 className="text-sm font-semibold text-fg">{x.titre}</h5>
                  {x.date && (
                    <Badge color="indigo" size="sm">
                      {x.date}
                    </Badge>
                  )}
                </div>
                {x.corps && x.corps !== x.titre && (
                  <div className="mt-0.5 text-xs text-muted [&_p]:my-1">
                    <Markdown>{x.corps}</Markdown>
                  </div>
                )}
              </li>
            ))}
          </ol>
        </Section>
      )}

      {d.contexte && (
        <Section
          icone={<ScrollText className="h-4 w-4 text-muted" />}
          titre="Contexte"
          badges={<span className="text-xs text-muted">ce que la fiche dit d&apos;autre</span>}
          defautOuvert={false}
          portees={[{ types: ["analyse", "narratif"] }, "tout"]}
        >
          <div className="text-sm text-fg">
            <Markdown>{d.contexte}</Markdown>
          </div>
        </Section>
      )}

      {d.autres.length > 0 && (
        <Section
          icone={<Layers className="h-4 w-4 text-muted" />}
          titre={`Autres blocs (${d.autres.length})`}
          defautOuvert={false}
          portees={[{ types: [...new Set(d.autres.map((b) => b.type_code))] }]}
        >
          <div className="space-y-4">
            {d.autres.map((b) => (
              <RenduElement key={b.id} noeud={b} cwd={chemin} />
            ))}
          </div>
        </Section>
      )}
    </>
  );
}

/* ── Modules : avancement d'ensemble, puis une carte par module ──────────── */

function Modules({ modules }: { modules: ModuleFiche[] }) {
  const [ouvert, setOuvert] = useState<number | null>(null);
  const [filtre, setFiltre] = useState<EtatModule | "">("");
  const parEtat = (e: EtatModule) => modules.filter((m) => m.etatNorme === e).length;
  const presents = ORDRE_ETATS.filter((e) => parEtat(e) > 0);
  const visibles = filtre ? modules.filter((m) => m.etatNorme === filtre) : modules;

  return (
    <Section
      icone={<Gauge className="h-4 w-4 text-emerald-500" />}
      titre={`Modules fonctionnels (${modules.length})`}
      badges={<span className="text-[11px] text-muted">clique un état pour filtrer, une carte pour le détail</span>}
      portees={[{ types: ["tableau"] }]}
    >

      <div className="flex h-3 overflow-hidden rounded-full bg-fg/5">
        {presents.map((e) => (
          <span
            key={e}
            className={ETAT_MODULE[e].plein}
            style={{ width: `${(parEtat(e) / modules.length) * 100}%` }}
            title={`${parEtat(e)} ${ETAT_MODULE[e].libelle}`}
          />
        ))}
      </div>
      <div className="mt-2 flex flex-wrap gap-1.5">
        {presents.map((e) => (
          <button
            key={e}
            type="button"
            aria-pressed={filtre === e}
            onClick={() => setFiltre((f) => (f === e ? "" : e))}
            className={`flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] transition ${
              filtre === e ? "border-fg/40 bg-fg/10 text-fg" : "border-bord text-muted hover:text-fg"
            }`}
          >
            <span className={`h-2.5 w-2.5 rounded-sm ${ETAT_MODULE[e].plein}`} />
            {ETAT_MODULE[e].libelle} · {parEtat(e)}
          </button>
        ))}
      </div>

      <div className="mt-3 grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-3">
        {visibles.map((m) => {
          const i = modules.indexOf(m);
          const e = ETAT_MODULE[m.etatNorme];
          const actif = ouvert === i;
          return (
            <button
              key={`${m.nom}-${i}`}
              type="button"
              onClick={() => setOuvert(actif ? null : i)}
              className={`flex flex-col gap-1 rounded-lg border border-l-4 border-bord ${e.liseré} bg-surface p-3 text-left transition hover:border-fg/30 ${
                actif ? "ring-2 ring-[#3f6fb5]/40" : ""
              }`}
            >
              <div className="flex items-center gap-2">
                <span className="truncate text-sm font-semibold text-fg">{m.nom}</span>
                {m.etat && (
                  <span className="ml-auto shrink-0">
                    <Badge color={e.badge} size="sm">
                      {m.etat}
                    </Badge>
                  </span>
                )}
              </div>
              {m.role && (
                <p className={`text-xs text-muted ${actif ? "" : "line-clamp-2"}`}>{sansMarkdown(m.role)}</p>
              )}
              {actif && m.autres.length > 0 && (
                <div className="mt-1 grid grid-cols-2 gap-1.5">
                  {m.autres.map((a) => (
                    <div key={a.cle} className="min-w-0 rounded-md border border-bord px-2 py-1">
                      <p className="text-[10px] font-semibold tracking-wide text-muted uppercase">{a.cle}</p>
                      <p className="truncate text-xs text-fg">{sansMarkdown(a.valeur)}</p>
                    </div>
                  ))}
                </div>
              )}
              {m.autres.length > 0 && (
                <ChevronDown
                  className={`h-3.5 w-3.5 self-end text-muted transition ${actif ? "rotate-180" : ""}`}
                />
              )}
            </button>
          );
        })}
      </div>
    </Section>
  );
}

/* ── Pièces ──────────────────────────────────────────────────────────────── */

/** Une section de la fiche : repliable, comme les grands blocs du reste de
 *  l'app (`Pliable`). Ouverte par défaut — la fiche se lit d'un trait. */
function Section({
  icone,
  titre,
  badges,
  defautOuvert = true,
  portees,
  children,
}: {
  icone: ReactNode;
  titre: string;
  badges?: ReactNode;
  defautOuvert?: boolean;
  /** Où vit la section dans `.solo/fiche.md` : son crayon y mène. */
  portees?: Portee[];
  children: ReactNode;
}) {
  const extrait = useExtrait(portees);
  const [edition, setEdition] = useState(false);
  return (
    <Pliable
      icone={icone}
      titre={titre}
      badges={badges}
      defautOuvert={defautOuvert}
      ouvert={edition ? true : undefined}
      actions={extrait && <BoutonCrayon actif={edition} onClick={() => setEdition((x) => !x)} />}
    >
      {edition && extrait ? <EditeurSource extrait={extrait} onFin={() => setEdition(false)} /> : children}
    </Pliable>
  );
}

/** L'en-tête de la fiche (front-matter et titre), ou toute sa source. */
function BandeauSource({ portee, onFin }: { portee: Portee; onFin: () => void }) {
  const extrait = useExtrait([portee]);
  if (!extrait) {
    return <p className="relative mt-4 text-xs text-muted">Cette fiche n&apos;a pas d&apos;en-tête à modifier.</p>;
  }
  return (
    <div className="relative mt-4">
      <EditeurSource extrait={extrait} onFin={onFin} />
    </div>
  );
}

function ListePerimetre({
  titre,
  items,
  icone,
  classe,
}: {
  titre: string;
  items: string[];
  icone: ReactNode;
  classe: string;
}) {
  return (
    <div>
      <p className="mb-1.5 text-[11px] font-semibold tracking-wide text-muted uppercase">{titre}</p>
      {items.length === 0 ? (
        <p className="text-xs text-muted italic">La fiche ne le dit pas.</p>
      ) : (
        <ul className="space-y-1.5">
          {items.map((x, i) => (
            <li key={i} className={`flex gap-2 rounded-lg border px-2.5 py-1.5 text-sm text-fg ${classe}`}>
              {icone}
              <span className="min-w-0 [&_p]:my-0">
                <Markdown>{x}</Markdown>
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function AucuneFiche() {
  return (
    <div className="flex flex-col items-center gap-2 py-10 text-center">
      <ScrollText className="h-10 w-10 text-muted/50" />
      <p className="text-sm font-medium text-fg">Pas encore de fiche pour ce projet</p>
      <p className="max-w-lg text-xs text-muted">
        Lance <code className="rounded bg-fg/10 px-1">/solo-fiche</code> dans Claude Code : il écrit{" "}
        <code className="rounded bg-fg/10 px-1">.solo/fiche.md</code> d&apos;après le code. Puis
        « Synchroniser ».
      </p>
    </div>
  );
}

function BoutonInit({ libelle, onClick, disabled }: { libelle: string; onClick: () => void; disabled: boolean }) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      title={`Créer le dossier ${libelle}/ manquant`}
      className="inline-flex items-center gap-1 rounded-md bg-emerald-500 px-2 py-1 text-xs font-medium text-nowrap text-white shadow transition hover:bg-emerald-400 disabled:opacity-50"
    >
      <PackagePlus className="h-3.5 w-3.5" />
      {libelle}
    </button>
  );
}

interface MentionProps {
  icone: typeof Terminal;
  couleur: string;
  texte: string;
  infobulle?: string;
  cta: string;
  aller: () => void;
  navigable?: boolean;
}

/** Une information présentée ailleurs : son résumé en quelques mots, et le
 *  bouton qui y mène. Jamais son détail. */
function Mention({ icone: Icone, couleur, texte, infobulle, cta, aller, navigable = true }: MentionProps) {
  return (
    <span
      title={infobulle}
      className="inline-flex items-center gap-2 rounded-full border border-bord bg-surface py-1 pr-1 pl-3 text-xs text-fg"
    >
      <Icone className={`h-3.5 w-3.5 ${couleur}`} />
      {texte}
      {navigable && (
        <button
          type="button"
          onClick={aller}
          className="inline-flex items-center gap-1 rounded-full bg-fg/10 px-2 py-0.5 font-medium hover:bg-fg/20"
        >
          {cta}
          <ArrowRight className="h-3 w-3" />
        </button>
      )}
    </span>
  );
}

/** Le choix de la version. Une seule version connue : on le dit, sans liste. */
function SelecteurVersion({
  versions,
  numero,
  onChoisir,
}: {
  versions: VersionFiche[];
  numero: number | null;
  onChoisir: (n: number | null) => void;
}) {
  if (versions.length < 2) {
    return (
      <span
        className="inline-flex items-center gap-1 rounded-full bg-fg/10 px-2.5 py-1 text-[11px] text-muted"
        title="Une nouvelle version apparaît à chaque synchronisation qui change .solo/fiche.md"
      >
        <History className="h-3 w-3" />
        {versions.length === 0 ? "aucune version" : "1 version"}
      </span>
    );
  }
  const actuelle = versions.find((v) => v.actuelle);
  return (
    <Select
      className="w-auto max-w-64"
      sizing="sm"
      value={numero ?? actuelle?.numero ?? ""}
      onChange={(e) => {
        const n = Number(e.target.value);
        onChoisir(versions.find((v) => v.numero === n)?.actuelle ? null : n);
      }}
      title="Versions de la fiche : une par synchronisation qui a changé .solo/fiche.md"
    >
      {versions.map((v) => (
        <option key={v.numero} value={v.numero}>
          {`v${v.numero} · ${dateVersion(v.recue_le)}${v.actuelle ? " · actuelle" : ""}`}
        </option>
      ))}
    </Select>
  );
}

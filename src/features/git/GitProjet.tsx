import { useCallback, useEffect, useState } from "react";
import { Badge, Button, Select, TextInput } from "../../components/ui";
import {
  ArrowDownToLine,
  ArrowUpFromLine,
  ChevronRight,
  CircleDot,
  Cloud,
  CloudOff,
  Copy,
  DownloadCloud,
  ExternalLink,
  Eye,
  File,
  Folder,
  FolderOpen,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  MonitorDown,
  Plus,
  RefreshCw,
  Rocket,
  Tag as TagIcon,
  Trash2,
  type LucideIcon,
} from "lucide-react";

import { SurfaceCard } from "../../components/SurfaceCard";
import { runnerApi } from "../../lib/bridge-api";
import { surMachine } from "../../lib/mode-client";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import { useWindowsStore } from "../../stores/windows";

interface Props {
  projetId: number;
}

interface EtatGit {
  estRepo: boolean;
  branche: string;
  upstream: string;
  ahead: number;
  behind: number;
  modifies: number;
  untracked: number;
  remote: string;
}

interface Commit {
  hash: string;
  sujet: string;
}
interface Entree {
  nom: string;
  dossier: boolean;
}

type Onglet = "fichiers" | "commits" | "branches" | "tags" | "mr" | "issues" | "deploiements";

const ONGLETS: { key: Onglet; label: string; icon: LucideIcon; distant?: boolean }[] = [
  { key: "fichiers", label: "Fichiers", icon: Folder },
  { key: "commits", label: "Commits", icon: GitCommitHorizontal },
  { key: "branches", label: "Branches", icon: GitBranch },
  { key: "tags", label: "Tags", icon: TagIcon },
  { key: "mr", label: "Merge Requests", icon: GitPullRequest, distant: true },
  { key: "issues", label: "Issues", icon: CircleDot, distant: true },
  { key: "deploiements", label: "Déploiements", icon: Rocket, distant: true },
];

/** Parse `git status --porcelain=v1 --branch`. */
function parseStatus(stdout: string): Omit<EtatGit, "estRepo" | "remote"> {
  let branche = "";
  let upstream = "";
  let ahead = 0;
  let behind = 0;
  let modifies = 0;
  let untracked = 0;
  for (const l of stdout.split("\n")) {
    if (l.startsWith("## ")) {
      const head = l.slice(3);
      const ab = head.match(/\[(.*)\]/);
      if (ab) {
        ahead = Number(ab[1].match(/ahead (\d+)/)?.[1] ?? 0);
        behind = Number(ab[1].match(/behind (\d+)/)?.[1] ?? 0);
      }
      const sansAb = head.replace(/\s*\[.*\]\s*$/, "");
      const [b, up] = sansAb.split("...");
      branche = b.replace(/^No commits yet on /, "").trim();
      upstream = up?.trim() ?? "";
    } else if (l.trim() !== "") {
      if (l.startsWith("??")) untracked++;
      else modifies++;
    }
  }
  return { branche, upstream, ahead, behind, modifies, untracked };
}

/** Parse la sortie de `git ls-tree` (un niveau) : `<mode> <type> <hash>\t<nom>`. */
function parseTree(stdout: string): Entree[] {
  return stdout
    .split("\n")
    .filter(Boolean)
    .map((l) => {
      const [meta, nom] = l.split("\t");
      const type = meta.split(/\s+/)[1];
      return { nom: nom ?? l, dossier: type === "tree" };
    })
    .sort((a, b) => Number(b.dossier) - Number(a.dossier) || a.nom.localeCompare(b.nom));
}

/** Page Git : état **réel** du dépôt local, obtenu en lançant des commandes git
 *  en arrière-plan (sans `%` : le runner passe par `cmd /C` sous Windows). Les
 *  onglets distants (MR/Issues/Déploiements) nécessitent la connexion au compte
 *  (à brancher via le vault). */
export function GitProjet({ projetId }: Props) {
  const projet = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  const ouvrir = useWindowsStore((s) => s.ouvrir);
  const notifier = useNotificationsStore((s) => s.notifier);

  const [etat, setEtat] = useState<EtatGit | null>(null);
  const [commits, setCommits] = useState<Commit[]>([]);
  const [branches, setBranches] = useState<{ nom: string; courante: boolean }[]>([]);
  const [tags, setTags] = useState<string[]>([]);
  const [fichiers, setFichiers] = useState<Entree[]>([]);
  const [dossier, setDossier] = useState("");
  // Branche parcourue dans l'onglet Fichiers ("" = branche courante / HEAD).
  const [brancheVue, setBrancheVue] = useState("");
  const [onglet, setOnglet] = useState<Onglet>("fichiers");
  const [chargement, setChargement] = useState(false);
  // Formulaires de création (CRUD local via CLI).
  const [nouvelleBranche, setNouvelleBranche] = useState("");
  const [brancheDepuis, setBrancheDepuis] = useState("");
  const [nouveauTag, setNouveauTag] = useState("");
  const [messageTag, setMessageTag] = useState("");

  const chemin = projet?.chemin;

  const charger = useCallback(async () => {
    if (!chemin) return;
    setChargement(true);
    const run = (cmd: string) => runnerApi.executer(cmd, chemin);
    try {
      const [statut, log, brs, tgs, remote] = await Promise.all([
        run("git status --porcelain=v1 --branch"),
        run("git log --oneline -n 15"),
        run("git branch"),
        run("git tag --sort=-creatordate"),
        run("git remote get-url origin"),
      ]);

      if (statut.code !== 0) {
        setEtat({
          estRepo: false,
          branche: "",
          upstream: "",
          ahead: 0,
          behind: 0,
          modifies: 0,
          untracked: 0,
          remote: "",
        });
        setCommits([]);
        setBranches([]);
        setTags([]);
        setFichiers([]);
        return;
      }

      setEtat({
        estRepo: true,
        remote: remote.code === 0 ? remote.stdout.trim() : "",
        ...parseStatus(statut.stdout),
      });

      setCommits(
        log.stdout
          .split("\n")
          .filter(Boolean)
          .map((l) => {
            const i = l.indexOf(" ");
            return i === -1
              ? { hash: l, sujet: "" }
              : { hash: l.slice(0, i), sujet: l.slice(i + 1) };
          }),
      );

      setBranches(
        brs.stdout
          .split("\n")
          .filter(Boolean)
          .map((l) => ({ nom: l.replace(/^\*?\s+/, "").trim(), courante: l.startsWith("*") })),
      );

      setTags(tgs.stdout.split("\n").filter(Boolean));
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setChargement(false);
    }
  }, [chemin, notifier]);

  // Arbre des fichiers d'un dossier, navigable sur la **branche choisie**.
  const chargerArbre = useCallback(
    (path: string, branche?: string) => {
      if (!chemin) return;
      const ref = (branche ?? brancheVue) || "HEAD";
      const cible = path ? `"${ref}:${path}"` : `"${ref}"`;
      runnerApi
        .executer(`git ls-tree ${cible}`, chemin)
        .then((tree) => setFichiers(tree.code === 0 ? parseTree(tree.stdout) : []))
        .catch(() => setFichiers([]));
    },
    [chemin, brancheVue],
  );

  useEffect(() => {
    setDossier("");
    chargerArbre("");
  }, [chargerArbre]);

  const entrerDossier = (nom: string) => {
    const p = dossier ? `${dossier}/${nom}` : nom;
    setDossier(p);
    chargerArbre(p);
  };
  const allerVers = (prefixe: string) => {
    setDossier(prefixe);
    chargerArbre(prefixe);
  };

  useEffect(() => {
    void charger();
  }, [charger]);

  if (!projet) {
    return <p className="p-6 text-sm text-muted">Ce projet n'existe plus.</p>;
  }

  const ouvrirDossier = () =>
    runnerApi
      .ouvrirChemin(projet.chemin, { action: "Ouvrir le dossier", projetId: projet.id })
      .catch((e) => notifier(String(e), "erreur"));

  // Opération git réelle (git gère l'auth via le credential manager OS). Une
  // action sortante (push) demande confirmation (cf. .claude/rules/security.md #6).
  const gitAction = (cmd: string, label: string, confirmer?: string) => {
    if (confirmer && !window.confirm(confirmer)) return;
    setChargement(true);
    // Un geste : depuis un téléphone, il est proposé à la machine.
    runnerApi
      .executerGeste(cmd, projet.chemin, { action: `${label} — ${cmd}`, projetId: projet.id })
      .then((r) => {
        const sortie = (r.stderr || r.stdout).trim();
        if (r.code === 0) notifier(`${label} : OK. ${sortie.slice(0, 160)}`, "succes");
        else notifier(`${label} échoué : ${sortie.slice(0, 200)}`, "erreur");
      })
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => {
        void charger();
        chargerArbre(dossier);
      });
  };

  const propre = etat && etat.modifies === 0 && etat.untracked === 0;

  // ── CRUD local (git CLI) ───────────────────────────────────────────────────
  const synchroniser = () => gitAction("git fetch --all --prune", "Synchronisé");

  const pousser = () =>
    gitAction("git push", "Push", "Pousser les commits locaux vers le dépôt distant ?");

  const creerBranche = () => {
    const nom = nouvelleBranche.trim();
    if (!nom) return;
    const depuis = brancheDepuis || etat?.branche || "HEAD";
    setNouvelleBranche("");
    gitAction(`git branch ${nom} ${depuis}`, `Branche ${nom} créée`);
  };
  const supprimerBranche = (nom: string) =>
    gitAction(`git branch -D ${nom}`, `Branche ${nom} supprimée`, `Supprimer la branche « ${nom} » ?`);
  const checkoutBranche = (nom: string) =>
    gitAction(`git checkout ${nom}`, `Bascule sur ${nom}`, propre ? undefined : `Basculer sur « ${nom} » malgré des changements non commités ?`);
  const parcourirBranche = (nom: string) => {
    setBrancheVue(nom);
    setDossier("");
    setOnglet("fichiers");
    chargerArbre("", nom);
  };

  const creerTag = () => {
    const nom = nouveauTag.trim();
    if (!nom) return;
    const msg = messageTag.trim();
    setNouveauTag("");
    setMessageTag("");
    const cmd = msg ? `git tag -a ${nom} -m "${msg.replace(/"/g, "'")}"` : `git tag ${nom}`;
    gitAction(cmd, `Tag ${nom} créé`);
  };
  const supprimerTag = (nom: string) =>
    gitAction(`git tag -d ${nom}`, `Tag ${nom} supprimé`, `Supprimer le tag « ${nom} » ?`);

  // URL web du dépôt (à partir du remote) pour l'ouverture « en ligne ».
  const urlWeb = (): string => {
    const r = etat?.remote ?? "";
    if (!r) return "";
    return r
      .replace(/^git@([^:]+):/, "https://$1/")
      .replace(/\.git$/, "");
  };
  const ouvrirEnLigne = () => {
    const url = urlWeb();
    if (!url) {
      notifier("Aucun remote configuré.", "info");
      return;
    }
    // Une adresse web s'ouvre là où l'on est : au téléphone, dans son navigateur.
    if (!surMachine()) {
      window.open(url, "_blank", "noopener");
      return;
    }
    runnerApi.ouvrirChemin(url).catch((e) => notifier(String(e), "erreur"));
  };
  // Ouvre le dépôt dans GitHub Desktop (CLI `github`) s'il est installé.
  const ouvrirGitDesktop = () =>
    runnerApi
      .lancerCommande("github .", projet.chemin, { action: "Ouvrir GitHub Desktop", projetId: projet.id })
      .catch(() => notifier("GitHub Desktop introuvable — utilise « En ligne ».", "info"));

  const compteur = (key: Onglet): number | null => {
    switch (key) {
      case "fichiers":
        return fichiers.length;
      case "commits":
        return commits.length;
      case "branches":
        return branches.length;
      case "tags":
        return tags.length;
      default:
        return null;
    }
  };

  return (
    <div className="h-full overflow-y-auto bg-surface p-6">
      {/* Entête dépôt — état réel. */}
      <SurfaceCard className="mb-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-3">
            <span className="flex h-12 w-12 shrink-0 items-center justify-center bg-orange-500/15 text-orange-500">
              <GitBranch className="h-6 w-6" />
            </span>
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-xl font-bold text-fg">{projet.nom}</h1>
                {etat?.estRepo ? (
                  <>
                    <Badge color="indigo" className="inline-flex items-center gap-1">
                      <GitBranch className="h-3 w-3" />
                      {etat.branche || "—"}
                    </Badge>
                    {propre ? (
                      <Badge color="success">à jour</Badge>
                    ) : (
                      <Badge color="warning">
                        {etat.modifies} modifié(s), {etat.untracked} non suivi(s)
                      </Badge>
                    )}
                    {etat.ahead > 0 && (
                      <Badge color="info" className="inline-flex items-center gap-1">
                        <ArrowUpFromLine className="h-3 w-3" />
                        {etat.ahead}
                      </Badge>
                    )}
                    {etat.behind > 0 && (
                      <Badge color="purple" className="inline-flex items-center gap-1">
                        <ArrowDownToLine className="h-3 w-3" />
                        {etat.behind}
                      </Badge>
                    )}
                  </>
                ) : (
                  <Badge color="failure">non versionné</Badge>
                )}
              </div>
              <p className="mt-1 inline-flex items-center gap-1.5 font-mono text-xs text-muted">
                {etat?.remote ? (
                  <>
                    <Cloud className="h-3.5 w-3.5" />
                    {etat.remote}
                  </>
                ) : (
                  <>
                    <CloudOff className="h-3.5 w-3.5" />
                    {etat?.estRepo ? "aucun remote" : projet.chemin}
                  </>
                )}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <Button
              color="light"
              size="sm"
              onClick={() => {
                void charger();
                chargerArbre(dossier);
              }}
              disabled={chargement}
            >
              <RefreshCw className={`mr-1.5 h-4 w-4 ${chargement ? "animate-spin" : ""}`} />
              Actualiser
            </Button>
            {etat?.estRepo && (
              <>
                <Button
                  color="light"
                  size="sm"
                  onClick={() => gitAction("git fetch --all --prune", "Fetch")}
                  disabled={chargement}
                  title="Récupérer les refs du distant (git fetch)"
                >
                  <DownloadCloud className="mr-1.5 h-4 w-4" />
                  Fetch
                </Button>
                <Button
                  color="blue"
                  size="sm"
                  onClick={() => gitAction("git pull --ff-only", "Pull")}
                  disabled={chargement || !etat.upstream}
                  title="Intégrer les commits distants (fast-forward)"
                >
                  <ArrowDownToLine className="mr-1.5 h-4 w-4" />
                  Pull
                  {etat.behind > 0 && (
                    <span className="ml-1 rounded bg-black/15 px-1 text-[10px]">{etat.behind}</span>
                  )}
                </Button>
                <Button
                  color="indigo"
                  size="sm"
                  onClick={() =>
                    gitAction(
                      "git push",
                      "Push",
                      "Pousser les commits locaux vers le dépôt distant ?",
                    )
                  }
                  disabled={chargement || !etat.upstream}
                  title="Pousser les commits locaux (git push)"
                >
                  <ArrowUpFromLine className="mr-1.5 h-4 w-4" />
                  Push
                  {etat.ahead > 0 && (
                    <span className="ml-1 rounded bg-black/15 px-1 text-[10px]">{etat.ahead}</span>
                  )}
                </Button>
              </>
            )}
            <Button color="green" size="sm" onClick={ouvrirDossier}>
              <FolderOpen className="mr-1.5 h-4 w-4" />
              Ouvrir le dossier
            </Button>
            <Button
              color="purple"
              size="sm"
              onClick={() => ouvrir(`Cloner ${projet.nom}`, { type: "clone", projetId: projet.id })}
            >
              <Copy className="mr-1.5 h-4 w-4" />
              Clone
            </Button>
          </div>
        </div>
      </SurfaceCard>

      {!etat?.estRepo && etat !== null ? (
        <SurfaceCard>
          <div className="flex flex-col items-center justify-center gap-2 py-16 text-center">
            <GitBranch className="h-12 w-12 text-muted/50" />
            <p className="text-sm font-medium text-fg">Pas un dépôt git</p>
            <p className="text-xs text-muted">
              Ce dossier n'est pas versionné. Initialise-le avec{" "}
              <code className="rounded bg-fg/10 px-1">git init</code>.
            </p>
          </div>
        </SurfaceCard>
      ) : (
        <>
          {/* Onglets. */}
          <nav className="mb-4 flex flex-wrap gap-1 border-b border-bord">
            {ONGLETS.map((o) => {
              const actif = o.key === onglet;
              const Icon = o.icon;
              const c = compteur(o.key);
              return (
                <button
                  key={o.key}
                  type="button"
                  onClick={() => setOnglet(o.key)}
                  className={`-mb-px flex items-center gap-1.5 border-b-2 px-3 py-2 text-sm transition ${
                    actif
                      ? "border-emerald-500 font-semibold text-fg"
                      : "border-transparent text-muted hover:text-fg"
                  }`}
                >
                  <Icon className="h-4 w-4" />
                  {o.label}
                  {c !== null && (
                    <span className="bg-fg/10 px-1.5 text-[11px] text-muted">{c}</span>
                  )}
                </button>
              );
            })}
          </nav>

          {/* Contenu de l'onglet. */}
          {onglet === "fichiers" && (
            <SurfaceCard padding="p-0">
              {/* Sélecteur de branche + synchro. */}
              <div className="flex flex-wrap items-center gap-2 border-b border-bord px-4 py-2.5">
                <GitBranch className="h-4 w-4 text-muted" />
                <Select
                  sizing="sm"
                  value={brancheVue || etat?.branche || ""}
                  onChange={(e) => {
                    setBrancheVue(e.target.value);
                    setDossier("");
                    chargerArbre("", e.target.value);
                  }}
                >
                  {branches.map((b) => (
                    <option key={b.nom} value={b.nom}>
                      {b.nom}
                      {b.courante ? " (courante)" : ""}
                    </option>
                  ))}
                </Select>
                <Button color="light" size="xs" onClick={synchroniser} disabled={chargement}>
                  <RefreshCw className={`mr-1 h-3.5 w-3.5 ${chargement ? "animate-spin" : ""}`} />
                  Synchroniser
                </Button>
              </div>
              {/* Fil d'Ariane : navigation dans l'arbre du dépôt. */}
              <div className="flex flex-wrap items-center gap-1 border-b border-bord px-4 py-2.5 text-sm">
                <button
                  type="button"
                  onClick={() => allerVers("")}
                  className={`transition hover:text-fg ${dossier ? "text-muted" : "font-semibold text-fg"}`}
                >
                  {brancheVue || etat?.branche || "racine"}
                </button>
                {dossier
                  .split("/")
                  .filter(Boolean)
                  .map((seg, i, arr) => {
                    const prefixe = arr.slice(0, i + 1).join("/");
                    const dernier = i === arr.length - 1;
                    return (
                      <span key={prefixe} className="flex items-center gap-1">
                        <ChevronRight className="h-3.5 w-3.5 text-muted" />
                        <button
                          type="button"
                          onClick={() => allerVers(prefixe)}
                          className={`transition hover:text-fg ${dernier ? "font-semibold text-fg" : "text-muted"}`}
                        >
                          {seg}
                        </button>
                      </span>
                    );
                  })}
              </div>
              {fichiers.length === 0 ? (
                <p className="px-4 py-12 text-center text-sm text-muted">Dossier vide.</p>
              ) : (
                <ul className="divide-y divide-bord">
                  {fichiers.map((f) =>
                    f.dossier ? (
                      <li key={f.nom}>
                        <button
                          type="button"
                          onClick={() => entrerDossier(f.nom)}
                          className="flex w-full items-center gap-2 px-4 py-2 text-left text-sm text-fg transition hover:bg-fg/5"
                        >
                          <Folder className="h-4 w-4 text-amber-500" />
                          {f.nom}
                          <ChevronRight className="ml-auto h-4 w-4 text-muted" />
                        </button>
                      </li>
                    ) : (
                      <li key={f.nom} className="flex items-center gap-2 px-4 py-2 text-sm text-fg">
                        <File className="h-4 w-4 text-muted" />
                        {f.nom}
                      </li>
                    ),
                  )}
                </ul>
              )}
            </SurfaceCard>
          )}

          {onglet === "commits" && (
            <SurfaceCard padding="p-0">
              <div className="flex flex-wrap items-center gap-2 border-b border-bord px-4 py-2.5">
                <span className="text-sm text-muted">
                  {etat && etat.ahead > 0 ? (
                    <span className="font-semibold text-amber-600">{etat.ahead} commit(s) non poussé(s)</span>
                  ) : (
                    "À jour avec le distant"
                  )}
                </span>
                <div className="ml-auto flex gap-2">
                  <Button color="light" size="xs" onClick={synchroniser} disabled={chargement}>
                    <RefreshCw className={`mr-1 h-3.5 w-3.5 ${chargement ? "animate-spin" : ""}`} />
                    Synchroniser
                  </Button>
                  <Button
                    color="indigo"
                    size="xs"
                    onClick={pousser}
                    disabled={chargement || !etat?.ahead}
                  >
                    <ArrowUpFromLine className="mr-1 h-3.5 w-3.5" />
                    Pousser {etat && etat.ahead > 0 ? `(${etat.ahead})` : ""}
                  </Button>
                </div>
              </div>
              {commits.length === 0 ? (
                <p className="px-4 py-12 text-center text-sm text-muted">Aucun commit.</p>
              ) : (
                <ul className="divide-y divide-bord">
                  {commits.map((c, i) => {
                    const nonPousse = i < (etat?.ahead ?? 0);
                    return (
                      <li
                        key={c.hash}
                        className={`flex items-center gap-3 px-4 py-2.5 ${nonPousse ? "bg-amber-500/10" : ""}`}
                      >
                        <GitCommitHorizontal
                          className={`h-4 w-4 shrink-0 ${nonPousse ? "text-amber-500" : "text-muted"}`}
                        />
                        <code className="shrink-0 rounded bg-fg/10 px-1.5 text-xs text-amber-600">
                          {c.hash}
                        </code>
                        <span className="truncate text-sm text-fg">{c.sujet}</span>
                        {nonPousse && (
                          <Badge color="warning" size="sm" className="ml-auto shrink-0">
                            non poussé
                          </Badge>
                        )}
                      </li>
                    );
                  })}
                </ul>
              )}
            </SurfaceCard>
          )}

          {onglet === "branches" && (
            <div className="space-y-3">
              {/* Créer une branche. */}
              <SurfaceCard>
                <div className="flex items-center gap-2">
                  <Plus className="h-4 w-4 text-emerald-500" />
                  <h3 className="text-sm font-bold text-fg">Créer une branche</h3>
                </div>
                <div className="flex flex-wrap items-end gap-2">
                  <div className="min-w-48 flex-1">
                    <label className="text-xs text-muted">Nom</label>
                    <TextInput
                      sizing="sm"
                      value={nouvelleBranche}
                      placeholder="feature/ma-feature"
                      onChange={(e) => setNouvelleBranche(e.target.value)}
                      onKeyDown={(e) => e.key === "Enter" && creerBranche()}
                    />
                  </div>
                  <div>
                    <label className="text-xs text-muted">Depuis</label>
                    <Select
                      sizing="sm"
                      value={brancheDepuis || etat?.branche || ""}
                      onChange={(e) => setBrancheDepuis(e.target.value)}
                    >
                      {branches.map((b) => (
                        <option key={b.nom} value={b.nom}>
                          {b.nom}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <Button color="green" size="sm" onClick={creerBranche} disabled={chargement}>
                    <Plus className="mr-1 h-4 w-4" />
                    Créer
                  </Button>
                </div>
                <div className="flex flex-wrap gap-2">
                  <Button color="light" size="xs" onClick={synchroniser} disabled={chargement}>
                    <RefreshCw className={`mr-1 h-3.5 w-3.5 ${chargement ? "animate-spin" : ""}`} />
                    Synchroniser
                  </Button>
                  <Button color="light" size="xs" onClick={ouvrirGitDesktop}>
                    <MonitorDown className="mr-1 h-3.5 w-3.5" />
                    GitHub Desktop
                  </Button>
                  <Button color="light" size="xs" onClick={ouvrirEnLigne} disabled={!etat?.remote}>
                    <ExternalLink className="mr-1 h-3.5 w-3.5" />
                    En ligne
                  </Button>
                </div>
              </SurfaceCard>

              <SurfaceCard padding="p-0">
                <ul className="divide-y divide-bord">
                  {branches.map((b) => (
                    <li key={b.nom} className="flex flex-wrap items-center gap-2 px-4 py-2.5 text-sm">
                      <GitBranch className={`h-4 w-4 ${b.courante ? "text-emerald-500" : "text-muted"}`} />
                      <span className={b.courante ? "font-semibold text-fg" : "text-fg"}>{b.nom}</span>
                      {b.courante && <Badge color="success" size="sm">courante</Badge>}
                      <div className="ml-auto flex gap-1">
                        <Button color="light" size="xs" onClick={() => parcourirBranche(b.nom)}>
                          <Eye className="mr-1 h-3.5 w-3.5" />
                          Parcourir
                        </Button>
                        {!b.courante && (
                          <>
                            <Button color="light" size="xs" onClick={() => checkoutBranche(b.nom)}>
                              Checkout
                            </Button>
                            <Button color="red" size="xs" outline onClick={() => supprimerBranche(b.nom)}>
                              <Trash2 className="h-3.5 w-3.5" />
                            </Button>
                          </>
                        )}
                      </div>
                    </li>
                  ))}
                </ul>
              </SurfaceCard>
            </div>
          )}

          {onglet === "tags" && (
            <div className="space-y-3">
              <SurfaceCard>
                <div className="flex items-center gap-2">
                  <Plus className="h-4 w-4 text-emerald-500" />
                  <h3 className="text-sm font-bold text-fg">Créer un tag</h3>
                </div>
                <div className="flex flex-wrap items-end gap-2">
                  <div>
                    <label className="text-xs text-muted">Nom (semver)</label>
                    <TextInput
                      sizing="sm"
                      value={nouveauTag}
                      placeholder="v1.0.0"
                      onChange={(e) => setNouveauTag(e.target.value)}
                      onKeyDown={(e) => e.key === "Enter" && creerTag()}
                    />
                  </div>
                  <div className="min-w-48 flex-1">
                    <label className="text-xs text-muted">Message (optionnel)</label>
                    <TextInput
                      sizing="sm"
                      value={messageTag}
                      placeholder="Release notes"
                      onChange={(e) => setMessageTag(e.target.value)}
                    />
                  </div>
                  <Button color="green" size="sm" onClick={creerTag} disabled={chargement}>
                    <Plus className="mr-1 h-4 w-4" />
                    Créer
                  </Button>
                  <Button color="light" size="sm" onClick={synchroniser} disabled={chargement}>
                    <RefreshCw className={`mr-1 h-4 w-4 ${chargement ? "animate-spin" : ""}`} />
                    Synchroniser
                  </Button>
                </div>
              </SurfaceCard>

              <SurfaceCard padding="p-0">
                {tags.length === 0 ? (
                  <p className="px-4 py-12 text-center text-sm text-muted">Aucun tag.</p>
                ) : (
                  <ul className="divide-y divide-bord">
                    {tags.map((t) => (
                      <li key={t} className="flex items-center gap-2 px-4 py-2 text-sm">
                        <TagIcon className="h-4 w-4 text-muted" />
                        <span className="text-fg">{t}</span>
                        <Button
                          color="red"
                          size="xs"
                          outline
                          className="ml-auto"
                          onClick={() => supprimerTag(t)}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </li>
                    ))}
                  </ul>
                )}
              </SurfaceCard>
            </div>
          )}

          {(onglet === "mr" || onglet === "issues" || onglet === "deploiements") && (
            <SurfaceCard>
              <div className="flex flex-col items-center justify-center gap-2 py-16 text-center">
                <Cloud className="h-12 w-12 text-muted/50" />
                <p className="text-sm font-medium text-fg">Distant — via CLI du fournisseur</p>
                <p className="max-w-md text-xs text-muted">
                  Merge requests, issues et déploiements passeront par la **CLI**
                  (`gh` pour GitHub, `glab` pour GitLab) avec le token du **vault**
                  (`GIT_TOKEN`) — pas d'API HTTP. À brancher (dis-moi le fournisseur).
                </p>
                <Button color="light" size="sm" onClick={ouvrirEnLigne} disabled={!etat?.remote}>
                  <ExternalLink className="mr-1.5 h-4 w-4" />
                  Ouvrir en ligne
                </Button>
              </div>
            </SurfaceCard>
          )}
        </>
      )}
    </div>
  );
}

import { useEffect, useState } from "react";
import { Badge, Button, Label, Select, Textarea, TextInput } from "../../components/ui";
import {
  ArrowLeft,
  ArrowRight,
  Bold,
  Check,
  FileText,
  FolderOpen,
  GitBranch,
  ImagePlus,
  Italic,
  Library,
  Lightbulb,
  Link as LinkIcon,
  List,
  ListOrdered,
  Plus,
  Rocket,
  Server,
  Sparkles,
  Trash2,
  Users,
} from "lucide-react";

import { SurfaceCard } from "../../components/SurfaceCard";
import { connaissanceApi, MiseEnFile, projetsApi, runnerApi, type Geste } from "../../lib/bridge-api";
import { choisirChemin } from "../../lib/choisir-chemin";
import { useCapacitesStore } from "../../stores/capacites";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import { useWindowsStore } from "../../stores/windows";
import { OUVERTURE_PROJET } from "../modules/declaration";
import { TYPES_SCAFFOLD } from "../project-detail/ScriptsProjet";

interface Props {
  fenetreId: string;
  tagInitial?: string;
}

const ETAPES = [
  { titre: "Identité", sous: "Nom & type", icon: FileText },
  { titre: "Stack", sous: "Technologies", icon: Library },
  { titre: "Infrastructure", sous: "Hébergement", icon: Server },
  { titre: "Intégrations", sous: "GitHub / GitLab", icon: GitBranch },
  { titre: "Équipe", sous: "Invitations", icon: Users },
  { titre: "Lancement", sous: "Confirmation", icon: Rocket },
];

const TYPES = [
  { val: "desktop", label: "Desktop" },
  { val: "mobile", label: "Mobile" },
  { val: "web", label: "Web" },
  { val: "cross", label: "Cross-plateforme" },
];

const CONSEILS: Record<number, string[]> = {
  0: [
    "Le nom sera affiché partout — choisissez quelque chose de mémorable.",
    "Le dossier du projet sera créé à l'emplacement choisi.",
    "Le type pré-remplit la stack (étape 2) de façon non destructive.",
  ],
  1: [
    "Réutilisez les stacks de vos autres projets (sans doublon).",
    "Front, back et base de données sont optionnels selon le type.",
    "Vous pourrez compléter la stack plus tard dans la fiche.",
  ],
  2: [
    "Déclarez vos serveurs web et base de données.",
    "Les identifiants iront au vault chiffré, jamais en clair.",
    "L'URL et la taille disque aident au suivi de déploiement.",
  ],
  3: [
    "Le token git permet de synchroniser le dépôt distant.",
    "Namespace = groupe/utilisateur GitLab ou organisation GitHub.",
    "Tout secret est stocké chiffré dans le vault.",
  ],
  4: [
    "Invitez par e-mail avec un rôle par membre.",
    "Le nom du groupe sert d'espace partagé.",
    "Vous pouvez démarrer seul et inviter plus tard.",
  ],
  5: [
    "Vérifiez le récapitulatif avant de lancer.",
    "« Lancer » créera le dossier, le .solo/ et initialisera git.",
    "La fiche du projet s'ouvrira ensuite automatiquement.",
  ],
};

const ASTUCES: Record<number, string[]> = {
  0: [
    'Un bon nom : court, distinctif, sans abréviation obscure.',
    'Commencez en « Privé » — vous pourrez changer plus tard.',
  ],
  1: ["Restez cohérent avec vos projets existants.", "Une stack minimale est plus facile à maintenir."],
  2: ["Un VPS suffit souvent pour démarrer.", "Séparez web et base de données si possible."],
  3: ["Utilisez un token à portée limitée.", "Vérifiez le namespace avant de pousser."],
  4: ["Définissez les rôles dès le départ.", "Limitez les accès au strict nécessaire."],
  5: ["Relisez le chemin et le nom du dossier.", "Le git sera initialisé avec un premier commit."],
};

interface CliDetectee {
  nom: string;
  cmd: string;
}

/** CLI d'init agrégées depuis le scaffold des autres projets (`script-scaffold`,
 *  ou `script-cli`, son ancien nom)
 *  (commandes dédupliquées). NB : une CLI (init, exécutée une fois) est
 *  distincte d'un `lancement` (séquence de dev répétée) — on ne lit donc pas
 *  `script-lancement` ici. */
function useClisDetectees(): CliDetectee[] {
  const [clis, setClis] = useState<CliDetectee[]>([]);
  useEffect(() => {
    let annule = false;
    projetsApi
      .lister()
      .then(async (projets) => {
        const parCmd = new Map<string, CliDetectee>();
        for (const p of projets) {
          try {
            const els = await connaissanceApi.lister(p.id);
            for (const e of els) {
              if (!TYPES_SCAFFOLD.includes(e.type_code)) continue;
              let commandes: Record<string, unknown>[] = [];
              try {
                const v = JSON.parse(e.valeur) as { props?: { commandes?: unknown[] } };
                if (Array.isArray(v.props?.commandes)) {
                  commandes = v.props.commandes as Record<string, unknown>[];
                }
              } catch {
                /* valeur non-JSON : ignorée */
              }
              for (const c of commandes) {
                const cmd = typeof c.cmd === "string" ? c.cmd : "";
                if (cmd === "" || parCmd.has(cmd)) continue;
                const nom =
                  (typeof c.code === "string" && c.code) ||
                  (typeof c.role === "string" && c.role) ||
                  cmd;
                parCmd.set(cmd, { nom: String(nom), cmd });
              }
            }
          } catch {
            /* projet sans connaissance : ignoré */
          }
        }
        if (!annule) setClis([...parCmd.values()].sort((a, b) => a.nom.localeCompare(b.nom)));
      })
      .catch(() => {});
    return () => {
      annule = true;
    };
  }, []);
  return clis;
}

function joindreChemin(localisation: string, nom: string): string {
  if (localisation.trim() === "" || nom.trim() === "") return localisation;
  const sep = localisation.includes("\\") ? "\\" : "/";
  return `${localisation.replace(/[\\/]+$/, "")}${sep}${nom.trim()}`;
}

/** Wizard de création de projet en 6 étapes, plein écran (réf. maquette GRAVEL).
 *  Phase 2 : collecte toutes les infos + crée le projet ; le scaffolding réel
 *  (dossier, terminal, .solo/, .claude/, git init) sera câblé en phase 3. */
export function CreateProjectWizard({ fenetreId, tagInitial }: Props) {
  // Troisième issue de `archi-capacites` : si ni le client ni l'agent ne savent
  // choisir un chemin, le bouton ne doit pas exister plutôt qu'échouer au clic.
  const peutChoisir =
    useCapacitesStore((s) => s.issue("choisir-chemin")) !== "masquer";
  const creer = useProjetsStore((s) => s.creer);
  const fermer = useWindowsStore((s) => s.fermer);
  const ouvrir = useWindowsStore((s) => s.ouvrir);
  const notifier = useNotificationsStore((s) => s.notifier);
  const clisDetectees = useClisDetectees();

  const [etape, setEtape] = useState(0);
  const [enCours, setEnCours] = useState(false);

  // Identité
  const [localisation, setLocalisation] = useState("");
  const [nom, setNom] = useState("");
  const [typeBase, setTypeBase] = useState("");
  // Précision/visibilité : champs retirés de l'UI identité — valeurs par défaut
  // conservées pour le récap et le type final.
  const [typePrecision] = useState("");
  const [visibilite] = useState("prive");
  const [description, setDescription] = useState("");
  const [icone, setIcone] = useState("");
  const [categorie, setCategorie] = useState(tagInitial ?? "");
  // Stack — CLI d'initialisation (≥ 2 = sous-projets dans des sous-dossiers).
  const [clis, setClis] = useState<{ commande: string; sousDossier: string }[]>([]);
  // Infrastructure
  const [hebergement, setHebergement] = useState("");
  const [webUrl, setWebUrl] = useState("");
  const [dbUrl, setDbUrl] = useState("");
  const [tailleDisque, setTailleDisque] = useState("");
  // Intégrations
  const [gitToken, setGitToken] = useState("");
  const [gitNamespace, setGitNamespace] = useState("");
  const [gitOrg, setGitOrg] = useState("");
  // Équipe
  const [groupe, setGroupe] = useState("");
  const [membres, setMembres] = useState<{ email: string; role: string }[]>([]);

  const cheminFinal = joindreChemin(localisation, nom);
  const etape0Ok = nom.trim() !== "" && localisation.trim() !== "" && typeBase !== "";
  const pct = Math.round(((etape + 1) / ETAPES.length) * 100);

  const suivant = () => setEtape((e) => Math.min(e + 1, ETAPES.length - 1));
  const precedent = () => setEtape((e) => Math.max(e - 1, 0));

  const choisirDossier = () => {
    choisirChemin({ titre: "Emplacement du projet", dossier: true })
      .then((c) => {
        if (typeof c === "string") setLocalisation(c);
      })
      .catch((e) => notifier(String(e), "erreur"));
  };

  const choisirIcone = () => {
    choisirChemin({
      titre: "Logo / icône",
      extensions: ["png", "jpg", "jpeg", "svg", "webp", "ico"],
    })
      .then((c) => {
        if (typeof c === "string") setIcone(c);
      })
      .catch((e) => notifier(String(e), "erreur"));
  };

  const ajouterCli = () => setClis((l) => [...l, { commande: "", sousDossier: "" }]);
  const majCli = (i: number, patch: Partial<{ commande: string; sousDossier: string }>) =>
    setClis((l) => l.map((x, j) => (j === i ? { ...x, ...patch } : x)));
  const retirerCli = (i: number) => setClis((l) => l.filter((_, j) => j !== i));

  const ajouterMembre = () => setMembres((m) => [...m, { email: "", role: "Développeur" }]);
  const majMembre = (i: number, patch: Partial<{ email: string; role: string }>) =>
    setMembres((m) => m.map((x, j) => (j === i ? { ...x, ...patch } : x)));
  const retirerMembre = (i: number) => setMembres((m) => m.filter((_, j) => j !== i));

  // « Lancer » = scaffolding minimal : dossier(s) + terminal(s) CLI + git init,
  // puis enregistrement du projet et ouverture de la Fiche. (Génération .solo/ +
  // .claude/ et persistance sécurisée des secrets : itérations suivantes.)
  const lancer = async () => {
    setEnCours(true);
    // Depuis un appareil, chaque étape qui touche la machine lui est **proposée**
    // (dans l'ordre : la file les montre dans l'ordre où elles sont venues) ;
    // l'assistant continue sans attendre la confirmation.
    let proposees = 0;
    const etape = async (faire: (g: Geste) => Promise<unknown>, action: string) => {
      try {
        await faire({ action: `Nouveau projet « ${nom.trim()} » : ${action}` });
      } catch (e) {
        if (e instanceof MiseEnFile) proposees++;
        else throw e;
      }
    };
    try {
      await etape((g) => runnerApi.creerDossier(cheminFinal, g), "créer le dossier");

      const actives = clis.filter((c) => c.commande.trim() !== "");
      if (actives.length <= 1) {
        if (actives[0]) {
          const cmd = actives[0].commande;
          await etape((g) => runnerApi.ouvrirTerminal(cmd, cheminFinal, g), cmd);
        }
      } else {
        for (let i = 0; i < actives.length; i++) {
          const c = actives[i];
          const sous = joindreChemin(cheminFinal, c.sousDossier.trim() || `projet-${i + 1}`);
          await etape((g) => runnerApi.creerDossier(sous, g), `créer ${sous}`);
          await etape((g) => runnerApi.ouvrirTerminal(c.commande, sous, g), c.commande);
        }
      }

      // Génère l'arbo .solo/ (connaissance seedée, dont le lancement) + .claude/.
      await etape(
        (g) =>
          connaissanceApi.genererSquelette(
            {
              nom: nom.trim(),
              chemin: cheminFinal,
              type: typePrecision.trim() || typeBase || null,
              description: description.trim() || null,
              commandes: actives.map((c, i) => ({
                cmd: c.commande,
                code: c.sousDossier.trim() || `cli-${i + 1}`,
              })),
            },
            undefined,
            g,
          ),
        "écrire .solo/ et .claude/",
      );

      // git init non bloquant (git peut être absent).
      try {
        await etape((g) => runnerApi.executerGeste("git init -b main", cheminFinal, g), "git init");
      } catch {
        /* git indisponible : on continue */
      }

      const projet = await creer(
        {
          nom: nom.trim(),
          chemin: cheminFinal,
          type: typePrecision.trim() || typeBase || null,
          description: description.trim() || null,
        },
        categorie.trim() || undefined,
      );
      // Ingère la connaissance fraîchement générée (non bloquant).
      try {
        await connaissanceApi.ingererProjet(projet.id);
      } catch {
        /* ingestion best-effort */
      }
      notifier(
        proposees > 0
          ? `Projet « ${projet.nom} » créé. ${proposees} étape(s) proposée(s) à ta machine : confirme-les dans Historique › File d'attente.`
          : `Projet « ${projet.nom} » créé.`,
        "succes",
      );
      // Ouvrir d'abord : le projet s'ouvre dans une autre fenêtre système, et
      // celle-ci attend que ce soit fait pour se fermer.
      ouvrir(projet.nom, { type: "module", projetId: projet.id, ...OUVERTURE_PROJET });
      fermer(fenetreId);
    } catch (e) {
      notifier(String(e), "erreur");
      setEnCours(false);
    }
  };

  return (
    <div className="flex h-full flex-col overflow-y-auto bg-surface">
      {/* Barre de progression globale. */}
      {/* <div className="h-1 w-full bg-fg/10">
        <div className="h-1 bg-emerald-500 transition-all" style={{ width: `${pct}%` }} />
      </div> */}

      {/* Entête. */}
      {/* <div className="flex items-center justify-between border-b border-bord px-6 py-3">
        <button
          type="button"
          onClick={() => fermer(fenetreId)}
          className="inline-flex items-center gap-1 text-sm text-muted transition hover:text-fg"
        >
          <ArrowLeft className="h-4 w-4" />
          Mes projets
        </button>
        <p className="text-sm font-medium text-fg">
          Créer un projet — Étape {etape + 1}/{ETAPES.length}
        </p>
        <p className="text-xs text-muted">{pct}% complété</p>
      </div> */}

      {/* Stepper. */}
      <div className="flex items-center gap-2 overflow-x-auto px-6 border-b border-bord min-h-10 py-10 mb-10 shadow">
        {ETAPES.map((s, i) => {
          const fait = i < etape;
          const actif = i === etape;
          return (
            <div key={s.titre} className="flex flex-1 items-center gap-2">
              <span
                className={`flex h-8 w-8 shrink-0 items-center justify-center text-xs font-semibold ${
                  actif
                    ? "bg-emerald-500 text-white"
                    : fait
                      ? "bg-emerald-500/20 text-emerald-600 dark:text-emerald-400"
                      : "bg-fg/10 text-muted"
                }`}
              >
                {fait ? <Check className="h-4 w-4" /> : i + 1}
              </span>
              <div className="hidden min-w-0 md:block">
                <p
                  className={`truncate text-sm ${
                    actif ? "font-semibold text-emerald-600 dark:text-emerald-400" : "text-muted"
                  }`}
                >
                  {s.titre}
                </p>
                <p className="truncate text-xs text-muted">{s.sous}</p>
              </div>
              {i < ETAPES.length - 1 && (
                <span className={`hidden h-0.5 flex-1 lg:block ${fait ? "bg-emerald-500" : "bg-fg/10"}`} />
              )}
            </div>
          );
        })}
      </div> 

      {/* Corps. */}
      <div className="w-full max-w-7xl m-auto space-y-4 p-6">
        <SurfaceCard>
          <div className="flex items-start justify-between">
            <div>
              <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                Étape {etape + 1} / {ETAPES.length}
              </p>
              <h2 className="text-2xl font-bold text-fg">{ETAPES[etape].titre}</h2>
              <p className="text-sm text-muted">{ETAPES[etape].sous}</p>
            </div>
            <div className="flex items-center gap-2">
              {etape === 0 && (
                <Badge color="failure" size="sm">
                  Requis
                </Badge>
              )}
              {(() => {
                const Icon = ETAPES[etape].icon;
                return <Icon className="h-6 w-6 text-emerald-500" />;
              })()}
            </div>
          </div>

          {/* ── Étape Identité ─────────────────────────────────────────── */}
          {etape === 0 && (
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              
              {/* Sans moyen de choisir un fichier, le champ n'a pas d'objet :
                  on le masque au lieu d'offrir une zone qui échouerait. */}
              {peutChoisir && (
                <div className="md:col-span-2">
                  <Label className="text-muted">Logo / Avatar</Label>
                  <button
                    type="button"
                    onClick={choisirIcone}
                    className="mt-1 flex w-full items-center justify-center gap-2 border border-dashed border-bord py-8 text-sm text-muted transition hover:bg-fg/5"
                  >
                    <ImagePlus className="h-5 w-5" />
                    {icone ? (
                      <span className="font-mono text-xs text-fg">{icone}</span>
                    ) : (
                      <span>
                        Cliquez pour <span className="text-emerald-600">parcourir</span> — PNG, JPG ou SVG
                      </span>
                    )}
                  </button>
                </div>
              )}

              <div className="md:col-span-2">
                <Label className="text-muted">
                  Emplacement<span className="text-rose-500">*</span>
                </Label>
                <div className="mt-1 flex gap-2">
                  <TextInput
                    className="flex-1"
                    placeholder="C:\\dev"
                    value={localisation}
                    onChange={(e) => setLocalisation(e.target.value)}
                  />
                  {peutChoisir && (
                    <Button color="light" onClick={choisirDossier}>
                      <FolderOpen className="mr-1.5 h-4 w-4" />
                      Parcourir
                    </Button>
                  )}
                </div>
                {cheminFinal && nom.trim() && (
                  <p className="mt-1 font-mono text-xs text-muted">→ {cheminFinal}</p>
                )}
              </div>

              <div>
                <Label className="text-muted">
                  Nom du projet<span className="text-rose-500">*</span>
                </Label>
                <TextInput
                  placeholder="Mon super projet…"
                  value={nom}
                  onChange={(e) => setNom(e.target.value)}
                />
              </div>
              <div>
                <Label className="text-muted">
                  Type de projet<span className="text-rose-500">*</span>
                </Label>
                <Select value={typeBase} onChange={(e) => setTypeBase(e.target.value)}>
                  <option value="">Sélectionner…</option>
                  {TYPES.map((t) => (
                    <option key={t.val} value={t.val}>
                      {t.label}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="md:col-span-2">
                <Label className="text-muted">Catégorie (tag)</Label>
                <TextInput
                  placeholder="web, jeux, outil…"
                  value={categorie}
                  onChange={(e) => setCategorie(e.target.value)}
                />
              </div>

              <div className="md:col-span-2">
                <Label className="text-muted">Description</Label>
                <div className="mt-1 flex items-center gap-1 border border-b-0 border-bord px-2 py-1 text-muted">
                  {[Bold, Italic, LinkIcon, List, ListOrdered].map((I, k) => (
                    <span key={k} className="p-1">
                      <I className="h-4 w-4" />
                    </span>
                  ))}
                </div>
                <Textarea
                  className="rounded-none!"
                  rows={10}
                  placeholder="Décrivez votre projet en quelques phrases…"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                />
              </div>

            </div>
          )}

          {/* ── Étape Stack = CLI d'initialisation (multi = sous-projets) ── */}
          {etape === 1 && (
            <div className="space-y-3">
              <p className="text-sm text-muted">
                Choisissez les CLI d'initialisation (CLI détectées sur vos autres
                projets, {clisDetectees.length} dispo.). Une CLI s'exécute une fois pour
                créer le projet (≠ lancement). Plusieurs CLI = plusieurs sous-projets
                (chacun dans son sous-dossier, son propre terminal).
              </p>

              {clis.length === 0 && (
                <p className="text-xs text-muted italic">
                  Aucune CLI — le dossier du projet sera simplement créé puis versionné.
                </p>
              )}

              {clis.map((c, i) => (
                <div key={i} className="grid grid-cols-1 gap-2 border border-bord p-3 md:grid-cols-[1fr_1fr_auto]">
                  <div>
                    <Label className="text-muted">CLI détectée</Label>
                    <Select value="" onChange={(e) => majCli(i, { commande: e.target.value })}>
                      <option value="">— choisir / personnaliser —</option>
                      {clisDetectees.map((d) => (
                        <option key={d.cmd} value={d.cmd}>
                          {d.nom} — {d.cmd}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div>
                    <Label className="text-muted">Commande</Label>
                    <TextInput
                      placeholder="npm create vite@latest ."
                      value={c.commande}
                      onChange={(e) => majCli(i, { commande: e.target.value })}
                    />
                  </div>
                  <div className="flex items-end gap-2">
                    {clis.length > 1 && (
                      <div>
                        <Label className="text-muted">Sous-dossier</Label>
                        <TextInput
                          className="w-32"
                          placeholder="web"
                          value={c.sousDossier}
                          onChange={(e) => majCli(i, { sousDossier: e.target.value })}
                        />
                      </div>
                    )}
                    <Button color="red" outline onClick={() => retirerCli(i)}>
                      <Trash2 className="h-4 w-4" />
                    </Button>
                  </div>
                </div>
              ))}

              <Button color="light" size="sm" onClick={ajouterCli}>
                <Plus className="mr-1.5 h-4 w-4" />
                Ajouter une CLI
              </Button>
            </div>
          )}

          {/* ── Étape Infrastructure ───────────────────────────────────── */}
          {etape === 2 && (
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              <div className="md:col-span-2">
                <Label className="text-muted">Type d'hébergement</Label>
                <Select value={hebergement} onChange={(e) => setHebergement(e.target.value)}>
                  <option value="">Sélectionner…</option>
                  <option value="vps">VPS</option>
                  <option value="mutualise">Mutualisé</option>
                  <option value="cloud">Cloud (PaaS)</option>
                  <option value="local">Local / auto-hébergé</option>
                </Select>
              </div>
              <div>
                <Label className="text-muted">Serveur web — URL</Label>
                <TextInput placeholder="https://…" value={webUrl} onChange={(e) => setWebUrl(e.target.value)} />
              </div>
              <div>
                <Label className="text-muted">Serveur DB — URL / hôte</Label>
                <TextInput placeholder="db.exemple:5432" value={dbUrl} onChange={(e) => setDbUrl(e.target.value)} />
              </div>
              <div>
                <Label className="text-muted">Taille disque</Label>
                <TextInput placeholder="ex : 40 Go" value={tailleDisque} onChange={(e) => setTailleDisque(e.target.value)} />
              </div>
              <p className="text-xs text-muted md:col-span-2">
                Les identifiants de connexion seront stockés chiffrés dans le vault (jamais en clair).
              </p>
            </div>
          )}

          {/* ── Étape Intégrations ─────────────────────────────────────── */}
          {etape === 3 && (
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              <div className="md:col-span-2">
                <Label className="text-muted">Token / identifiant git</Label>
                <TextInput
                  type="password"
                  placeholder="glpat-… / ghp_…"
                  value={gitToken}
                  onChange={(e) => setGitToken(e.target.value)}
                />
              </div>
              <div>
                <Label className="text-muted">Namespace</Label>
                <TextInput placeholder="groupe / utilisateur" value={gitNamespace} onChange={(e) => setGitNamespace(e.target.value)} />
              </div>
              <div>
                <Label className="text-muted">Organisation</Label>
                <TextInput placeholder="organisation" value={gitOrg} onChange={(e) => setGitOrg(e.target.value)} />
              </div>
            </div>
          )}

          {/* ── Étape Équipe ───────────────────────────────────────────── */}
          {etape === 4 && (
            <div className="space-y-4">
              <div>
                <Label className="text-muted">Nom du groupe</Label>
                <TextInput placeholder="Équipe du projet" value={groupe} onChange={(e) => setGroupe(e.target.value)} />
              </div>
              <div className="space-y-2">
                {membres.map((m, i) => (
                  <div key={i} className="flex gap-2">
                    <TextInput
                      className="flex-1"
                      placeholder="email@exemple.com"
                      value={m.email}
                      onChange={(e) => majMembre(i, { email: e.target.value })}
                    />
                    <TextInput
                      className="w-40"
                      placeholder="Rôle"
                      value={m.role}
                      onChange={(e) => majMembre(i, { role: e.target.value })}
                    />
                    <Button color="red" outline onClick={() => retirerMembre(i)}>
                      <Trash2 className="h-4 w-4" />
                    </Button>
                  </div>
                ))}
                <Button color="light" size="sm" onClick={ajouterMembre}>
                  <Plus className="mr-1.5 h-4 w-4" />
                  Ajouter un membre
                </Button>
              </div>
            </div>
          )}

          {/* ── Étape Lancement (résumé) ───────────────────────────────── */}
          {etape === 5 && (
            <dl className="grid grid-cols-1 gap-x-6 gap-y-2 text-sm md:grid-cols-2">
              <Recap libelle="Nom" valeur={nom || "—"} />
              <Recap libelle="Dossier" valeur={cheminFinal || "—"} />
              <Recap libelle="Type" valeur={[typeBase, typePrecision].filter(Boolean).join(" · ") || "—"} />
              <Recap libelle="Visibilité" valeur={visibilite === "prive" ? "Privé" : "Public"} />
              <Recap
                libelle="CLI / sous-projets"
                valeur={
                  clis
                    .filter((c) => c.commande.trim())
                    .map((c) => (c.sousDossier ? `${c.sousDossier}: ${c.commande}` : c.commande))
                    .join(" · ") || "—"
                }
              />
              <Recap libelle="Hébergement" valeur={hebergement || "—"} />
              <Recap libelle="Git" valeur={[gitNamespace, gitOrg].filter(Boolean).join(" / ") || "—"} />
              <Recap libelle="Équipe" valeur={`${membres.length} membre(s)${groupe ? ` · ${groupe}` : ""}`} />
              <Recap libelle="Catégorie" valeur={categorie || "—"} />
            </dl>
          )}

          {/* Avancement. */}
          <div className="mt-2">
            <div className="mb-1 flex items-center justify-between text-xs text-muted">
              <span>Avancement</span>
              <span className="font-semibold text-fg">{pct}%</span>
            </div>
            <div className="h-1 w-full bg-fg/10">
              <div className="h-1 bg-emerald-500 transition-all" style={{ width: `${pct}%` }} />
            </div>
          </div>
        </SurfaceCard>

        {/* Navigation. */}
        <div className="flex items-center justify-between">
          <Button color="light" onClick={precedent} disabled={etape === 0 || enCours}>
            <ArrowLeft className="mr-1.5 h-4 w-4" />
            Précédent
          </Button>
          {etape < ETAPES.length - 1 ? (
            <Button className="bg-emerald-500 hover:bg-emerald-600 text-white" color="success" onClick={suivant} disabled={etape === 0 && !etape0Ok}>
              Continuer
              <ArrowRight className="ml-1.5 h-4 w-4" />
            </Button>
          ) : (
            <Button color="success" onClick={() => void lancer()} disabled={enCours || !etape0Ok}>
              <Rocket className="mr-1.5 h-4 w-4" />
              {enCours ? "Création…" : "Lancer"}
            </Button>
          )}
        </div>

        {/* Conseil. */}
        <SurfaceCard>
          <div className="flex items-center justify-between">
            <div>
              <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">Conseil</p>
              <h3 className="text-lg font-bold text-emerald-600 dark:text-emerald-400">
                {ETAPES[etape].titre} du projet
              </h3>
            </div>
            <Lightbulb className="h-5 w-5 text-emerald-500" />
          </div>
          <ul className="space-y-1.5">
            {CONSEILS[etape].map((c) => (
              <li key={c} className="flex gap-2 text-sm text-fg/90">
                <span className="text-emerald-500">•</span>
                {c}
              </li>
            ))}
          </ul>
        </SurfaceCard>

        {/* Recommandations. */}
        <SurfaceCard>
          <div className="flex items-center justify-between">
            <div>
              <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                Recommandations
              </p>
              <h3 className="text-lg font-bold text-fg">
                <span className="text-amber-500">{ASTUCES[etape].length}</span> pistes
              </h3>
            </div>
            <Sparkles className="h-5 w-5 text-amber-500" />
          </div>
          <ul className="divide-y divide-bord">
            {ASTUCES[etape].map((a) => (
              <li key={a} className="py-2 text-sm text-fg/90">
                {a}
              </li>
            ))}
          </ul>
        </SurfaceCard>
      </div>
    </div>
  );
}

function Recap({ libelle, valeur }: { libelle: string; valeur: string }) {
  return (
    <div className="flex gap-2">
      <dt className="w-28 shrink-0 text-muted">{libelle}</dt>
      <dd className="min-w-0 flex-1 break-all text-fg">{valeur}</dd>
    </div>
  );
}

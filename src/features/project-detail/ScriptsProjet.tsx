import { useState } from "react";
import { Button } from "../../components/ui";
import {
  AppWindow,
  Code2,
  FolderOpen,
  Hammer,
  Play,
  Plus,
  Rocket,
  Sparkles,
  TerminalSquare,
  TestTube,
  type LucideIcon,
} from "lucide-react";

import { Pliable } from "../../components/Pliable";
import { BoutonExecution } from "./TerminalExecution";
import { FormulaireScript } from "./FormulaireScript";
import { MiseEnFile, runnerApi, terminalApi } from "../../lib/bridge-api";
import { useTerminalStore } from "../../stores/terminal";
import { useNotificationsStore } from "../../stores/notifications";
import type { NoeudConnaissance } from "../connaissance/RenduElement";

interface Props {
  projet: { id: number; chemin: string };
  scripts: NoeudConnaissance[];
}

/** Pré-check d'une commande : la ressource est-elle déjà active ? */
export interface Check {
  cmd: string;
  attendu: string;
}

/** Une étape d'un script : commande shell + pré-check optionnel. Les quatre
 *  derniers champs décrivent une étape de **scaffold** (`script/scaffold.md`) :
 *  ce qu'elle met en place, où, et pourquoi. Facultatifs partout. */
export interface Etape {
  code: string;
  cmd: string;
  label: string;
  role: string;
  auto: boolean;
  ordre: number;
  cwd?: string;
  check?: Check;
  type?: string;
  cree?: string;
  ou?: string;
  pourquoi?: string;
}

export type Statut = "idle" | "verif" | "actif" | "lance" | "erreur";

const s = (v: unknown, d = ""): string => (typeof v === "string" ? v : d);

function parseCheck(v: unknown): Check | undefined {
  if (!v || typeof v !== "object") return undefined;
  const o = v as Record<string, unknown>;
  const cmd = s(o.cmd);
  if (cmd === "") return undefined;
  return { cmd, attendu: s(o.attendu) };
}

/** Lit `props.commandes` d'un nœud `script-*` et le normalise en étapes. */
export function parseEtapes(node: NoeudConnaissance): Etape[] {
  const cmds = Array.isArray(node.props.commandes) ? node.props.commandes : [];
  return cmds
    .map((c, i) => {
      const o = c as Record<string, unknown>;
      return {
        code: s(o.code) || `etape-${i + 1}`,
        cmd: s(o.cmd),
        label: s(o.label) || s(o.code) || s(o.cmd),
        role: s(o.role),
        auto: o.auto !== false,
        ordre: typeof o.ordre === "number" ? o.ordre : i + 1,
        cwd: o.cwd ? s(o.cwd) : undefined,
        check: parseCheck(o.check),
        type: s(o.type) || undefined,
        cree: s(o.cree) || undefined,
        ou: s(o.ou) || undefined,
        pourquoi: s(o.pourquoi) || undefined,
      };
    })
    .filter((e) => e.cmd !== "")
    .sort((a, b) => a.ordre - b.ordre);
}

const TITRES: Record<string, string> = {
  "script-lancement": "Lancement",
  "script-build": "Build",
  "script-test": "Tests",
  "script-deploy": "Déploiement",
};

function titreScript(node: NoeudConnaissance): string {
  if (TITRES[node.type_code]) return TITRES[node.type_code];
  const nom = node.cle ?? node.type_code.replace(/^script-/, "");
  return nom.charAt(0).toUpperCase() + nom.slice(1);
}

function iconeScript(node: NoeudConnaissance): LucideIcon {
  switch (node.type_code) {
    case "script-lancement":
      return Rocket;
    case "script-build":
      return Hammer;
    case "script-test":
      return TestTube;
    default:
      return TerminalSquare;
  }
}

function iconeEtape(e: Etape): LucideIcon {
  const t = `${e.role} ${e.label} ${e.cmd}`.toLowerCase();
  if (/claude/.test(t)) return Sparkles;
  if (/code|vscode|studio/.test(t)) return Code2;
  if (/start|open|url|http|navig/.test(t)) return AppWindow;
  return TerminalSquare;
}

export const PASTILLE: Record<Statut, string> = {
  idle: "bg-zinc-400",
  verif: "animate-pulse bg-amber-400",
  actif: "bg-sky-400",
  lance: "bg-emerald-400",
  erreur: "bg-rose-400",
};

/** L'exécution des étapes d'un script, partagée par les cartes de séquence et
 *  la section Scaffold : une seule règle pour « lancer une étape ». */
export function useExecution(titre: string, cwd: string, projetId: number) {
  const notifier = useNotificationsStore((st) => st.notifier);
  const choisirSession = useTerminalStore((st) => st.choisir);
  const [statuts, setStatuts] = useState<Record<string, Statut>>({});
  // La session de terminal de chaque étape lancée : « Exécution » l'ouvre.
  const [sessions, setSessions] = useState<Record<string, number>>({});
  const [enCours, setEnCours] = useState(false);

  const setStatut = (code: string, st: Statut) =>
    setStatuts((prev) => ({ ...prev, [code]: st }));

  // Exécute une étape : pré-check (si présent) puis activation si nécessaire.
  // Renvoie true si la ressource a été (ou était déjà) disponible.
  const executerEtape = async (e: Etape): Promise<boolean> => {
    const dirEtape = e.cwd ? `${cwd.replace(/[/\\]+$/, "")}\\${e.cwd}` : cwd;

    if (e.check) {
      setStatut(e.code, "verif");
      try {
        const r = await runnerApi.executer(e.check.cmd, dirEtape);
        const active =
          r.code === 0 &&
          (e.check.attendu === "" || r.stdout.includes(e.check.attendu));
        if (active) {
          setStatut(e.code, "actif"); // déjà active → on n'active pas
          return true;
        }
      } catch {
        /* check en échec → on tente l'activation ci-dessous */
      }
    }
    // Une session de terminal plutôt qu'un processus lâché : la sortie se suit
    // dans le panneau Exécution, et un échec ne passe plus en silence.
    const id = await terminalApi.demarrer(e.label, e.cmd, dirEtape, {
      action: `${titre} — ${e.label}`,
      projetId,
    });
    setSessions((prev) => ({ ...prev, [e.code]: id }));
    choisirSession(projetId, id);
    setStatut(e.code, "lance");
    return true;
  };

  const lancerSequence = async (etapes: Etape[]) => {
    setEnCours(true);
    try {
      // Depuis un téléphone, chaque étape est proposée à la machine : on les
      // propose toutes au lieu de s'arrêter à la première.
      let proposees = 0;
      for (const e of etapes.filter((x) => x.auto)) {
        try {
          await executerEtape(e);
        } catch (err) {
          if (!(err instanceof MiseEnFile)) throw err;
          proposees += 1;
        }
      }
      notifier(
        proposees > 0
          ? `Séquence « ${titre} » envoyée à ta machine (${proposees} étape(s)) : à confirmer là-bas, dans Historique › File d'attente.`
          : `Séquence « ${titre} » lancée.`,
        proposees > 0 ? "info" : "succes",
      );
    } catch (err) {
      notifier(String(err), "erreur");
    } finally {
      setEnCours(false);
    }
  };

  const lancerEtape = (e: Etape) => {
    executerEtape(e)
      .then(() => notifier(`« ${e.label} » lancé.`, "succes"))
      .catch((err) => {
        if (!(err instanceof MiseEnFile)) setStatut(e.code, "erreur");
        notifier(String(err), "erreur");
      });
  };

  return { statuts, sessions, enCours, lancerSequence, lancerEtape };
}

/** Une card par script (`.solo/script/<nom>.md`), repliable. « Lancer la
 *  séquence » exécute les étapes `auto` dans l'ordre ; chaque étape avec un
 *  `check` n'active la ressource que si elle ne répond pas déjà (pré-check
 *  déclaratif, pas codé en dur). Chaque étape a son propre « Lancer », et à
 *  côté, « Exécution » qui montre sa sortie en temps réel. */
/** Le nom de fichier d'une séquence (`script/<nom>.md`). */
function nomScript(node: NoeudConnaissance): string {
  return node.cle ?? node.type_code.replace(/^script-/, "");
}

function CarteScript({
  node,
  cwd,
  projetId,
  onAjouter,
}: {
  node: NoeudConnaissance;
  cwd: string;
  projetId: number;
  onAjouter: () => void;
}) {
  const etapes = parseEtapes(node);
  const { statuts, sessions, enCours, lancerSequence: lancer, lancerEtape } = useExecution(
    titreScript(node),
    cwd,
    projetId,
  );
  const lancerSequence = () => void lancer(etapes);

  const Icon = iconeScript(node);

  return (
    <Pliable
      icone={<Icon className="h-5 w-5 text-fg" />}
      titre={titreScript(node)}
      badges={
        <span className="text-[11px] text-muted">
          {etapes.length} commande{etapes.length > 1 ? "s" : ""}
        </span>
      }
      actions={
        <>
          <Button color="light" size="xs" onClick={onAjouter} title="Ajouter des étapes au bout de cette séquence">
            <Plus className="h-3.5 w-3.5" />
            <span className="sr-only">Ajouter une étape</span>
          </Button>
          {etapes.length > 0 && (
            <>
              <Button color="dark" size="xs" disabled={enCours} onClick={lancerSequence}>
                <Play className="mr-1 h-3.5 w-3.5" />
                {enCours ? "En cours…" : "Lancer la séquence"}
              </Button>
              <BoutonExecution projetId={projetId} />
            </>
          )}
        </>
      }
      className="bg-surface!"
    >
      <div className="-m-4 divide-y divide-bord">
        {etapes.length === 0 ? (
          <p className="px-4 py-3 text-xs text-muted italic">
            Aucune commande déclarée dans ce script.
          </p>
        ) : (
          etapes.map((e) => {
            const EtapeIcon = iconeEtape(e);
            const statut = statuts[e.code] ?? "idle";
            return (
              // Au téléphone, les boutons passent sous le libellé au lieu de
              // l'écraser : une colonne de texte ne descend jamais sous 12 rem.
              <div key={e.code} className="flex flex-wrap items-center gap-x-3 gap-y-2 px-4 py-2.5">
                <div className="flex min-w-48 flex-1 items-center gap-3 max-md:basis-full">
                  <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${PASTILLE[statut]}`} />
                  <EtapeIcon className="h-4 w-4 shrink-0 text-muted" />
                  <div className="min-w-0 flex-1">
                    <p className="break-words text-sm text-fg">{e.label}</p>
                    <code className="block break-all text-[11px] text-muted">{e.cmd}</code>
                  </div>
                </div>
                <div className="ml-auto flex shrink-0 items-center gap-2">
                  {e.check && (
                    <span className="text-[10px] text-muted uppercase">pré-check</span>
                  )}
                  <Button
                    color="light"
                    size="xs"
                    disabled={enCours}
                    onClick={() => lancerEtape(e)}
                  >
                    Lancer
                  </Button>
                  <BoutonExecution projetId={projetId} session={sessions[e.code]} />
                </div>
              </div>
            );
          })
        )}
      </div>
    </Pliable>
  );
}

/** Le scaffold : `script/scaffold.md`, et `script/cli.md`, son ancien nom
 *  (projets écrits avant le renommage). Il a sa propre section. */
export const TYPES_SCAFFOLD: readonly string[] = ["script-scaffold", "script-cli"];

/** Les séquences d'un arbre de connaissance : les `script-*`, sauf le scaffold.
 *  Partagé par la Fiche et l'onglet Lancement, pour qu'ils montrent les mêmes
 *  cartes. */
export function noeudsScripts(arbre: NoeudConnaissance[]): NoeudConnaissance[] {
  return arbre.filter(
    (n) => n.type_code.startsWith("script-") && !TYPES_SCAFFOLD.includes(n.type_code),
  );
}

/** Le scaffold d'un arbre : `scaffold.md` d'abord, l'ancien `cli.md` ensuite. */
export function noeudsScaffold(arbre: NoeudConnaissance[]): NoeudConnaissance[] {
  return TYPES_SCAFFOLD.flatMap((t) => arbre.filter((n) => n.type_code === t));
}

/** Section « Scripts du projet » : une carte repliable par séquence
 *  (lancement, build, tests…) issue de `.solo/script/<nom>.md`. Repli « Ouvrir
 *  le dossier » si aucune. */
export function ScriptsProjet({ projet, scripts }: Props) {
  const notifier = useNotificationsStore((st) => st.notifier);
  // `null` : pas de formulaire ; `""` : nouvelle séquence ; sinon, la séquence
  // qu'on allonge.
  const [ajout, setAjout] = useState<string | null>(null);
  const existants = scripts.map(nomScript);
  const ouvrirDossier = () =>
    runnerApi
      .ouvrirChemin(projet.chemin, { action: "Ouvrir le dossier", projetId: projet.id })
      .catch((e) => notifier(String(e), "erreur"));

  return (
    <Pliable
      icone={<TerminalSquare className="h-4 w-4 text-muted" />}
      titre="Scripts du projet"
      badges={<span className="text-[11px] text-muted">{scripts.length}</span>}
      actions={
        <>
          <Button color="indigo" size="xs" onClick={() => setAjout("")}>
            <Plus className="mr-1 h-3.5 w-3.5" />
            Script
          </Button>
          <Button color="light" size="xs" onClick={ouvrirDossier}>
            <FolderOpen className="mr-1 h-3.5 w-3.5" />
            Ouvrir le dossier
          </Button>
        </>
      }
    >
      {ajout !== null && (
        <div className="mb-3">
          <FormulaireScript
            key={ajout}
            projetId={projet.id}
            existants={existants}
            nomInitial={ajout}
            onFin={() => setAjout(null)}
          />
        </div>
      )}
      {scripts.length === 0 ? (
        <div className="flex flex-wrap items-center gap-3">
          <span className="flex h-9 w-9 shrink-0 items-center justify-center bg-fg/5 text-fg">
            <FolderOpen className="h-5 w-5" />
          </span>
          <div className="min-w-0 flex-1 max-md:min-w-[calc(100%-3rem)]">
            <p className="text-sm font-semibold text-fg">Aucun script</p>
            <p className="text-xs text-muted">
              Déclarez des séquences dans <code>.solo/script/</code> (lancement, build…).
            </p>
          </div>
          <Button color="dark" size="sm" onClick={ouvrirDossier}>
            Ouvrir
          </Button>
        </div>
      ) : (
        <div className="space-y-3">
          {scripts.map((node) => (
            <CarteScript
              key={node.id}
              node={node}
              cwd={projet.chemin}
              projetId={projet.id}
              onAjouter={() => setAjout(nomScript(node))}
            />
          ))}
        </div>
      )}
    </Pliable>
  );
}

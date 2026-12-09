import { useCallback, useEffect, useState } from "react";
import { Check, CloudOff, RefreshCw, Send, Smartphone, Trash2, X } from "lucide-react";

import { Badge, Button } from "../../components/ui";
import { fileApi, type GesteGarde } from "../../lib/bridge-api";
import { surMachine } from "../../lib/mode-client";
import { useNotificationsStore } from "../../stores/notifications";
import type { CommandeEnAttente } from "../../types";
import { Bloc, Pile } from "../modules/onglets/cadre";

/** Ancienneté lisible d'une date ISO. */
function depuis(iso: string): string {
  const s = Math.floor((Date.now() - new Date(iso).getTime()) / 1000);
  if (s < 90) return "à l'instant";
  if (s < 3600) return `il y a ${Math.floor(s / 60)} min`;
  if (s < 86_400) return `il y a ${Math.floor(s / 3600)} h`;
  return `il y a ${Math.floor(s / 86_400)} j`;
}

const STATUT: Record<CommandeEnAttente["statut"], { libelle: string; couleur: "warning" | "success" | "failure" | "gray" }> = {
  "a-confirmer": { libelle: "à confirmer", couleur: "warning" },
  executee: { libelle: "exécutée", couleur: "success" },
  echouee: { libelle: "échouée", couleur: "failure" },
  refusee: { libelle: "refusée", couleur: "gray" },
};

/** Les arguments, lisibles : la commande d'abord, puis le reste. */
function argumentsLisibles(json: string): string {
  try {
    const a = JSON.parse(json) as Record<string, unknown>;
    return Object.entries(a)
      .filter(([, v]) => v !== null && v !== undefined)
      .map(([k, v]) => `${k} : ${typeof v === "string" ? v : JSON.stringify(v)}`)
      .join("\n");
  } catch {
    return json;
  }
}

/** Historique › File d'attente — les gestes faits depuis un appareil (lancer,
 *  committer, pousser, ouvrir un terminal…) qui attendent d'être confirmés
 *  devant la machine.
 *
 *  ```
 *  ┌ Sur ce téléphone, hors connexion (2) ─────────────── [Envoyer] ┐  ← appareil
 *  ├ À confirmer (1) ───────────────────────────────────────────────┤
 *  │ Pousser — git push        Téléphone · il y a 3 min             │
 *  │   commande : git push                [Exécuter] [Refuser]      │  ← machine
 *  ├ Décidées ──────────────────────────────────────────────────────┤
 *  │ Lancer « PIFE » — dev     exécutée                             │
 *  └────────────────────────────────────────────────────────────────┘
 *  ```
 *
 *  Sur la machine, chaque geste montre **exactement** ce qui s'exécutera, et
 *  rien ne part sans un clic (`security.md` §6). Sur un appareil, on voit ses
 *  propositions — la décision appartient à la machine. */
export function FileAttente({ projetId }: { projetId: number }) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const machine = surMachine();
  const [commandes, setCommandes] = useState<CommandeEnAttente[] | null>(null);
  const [locale, setLocale] = useState<GesteGarde[]>(() => fileApi.locale());
  const [toutes, setToutes] = useState(false);
  const [enCours, setEnCours] = useState<number | null>(null);

  const charger = useCallback(async () => {
    setLocale(fileApi.locale());
    try {
      setCommandes((await fileApi.lister()).commandes);
    } catch (e) {
      // Hors connexion : la liste reste celle d'avant, la file locale suffit.
      if (commandes === null) setCommandes([]);
      if (!String(e).startsWith("HorsConnexion")) notifier(String(e), "erreur");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [notifier]);

  useEffect(() => {
    void charger();
    // D'autres appareils proposent pendant qu'on regarde : on relit.
    const minuterie = window.setInterval(() => void charger(), 5000);
    const surLocale = () => setLocale(fileApi.locale());
    window.addEventListener("solo-file-locale", surLocale);
    return () => {
      window.clearInterval(minuterie);
      window.removeEventListener("solo-file-locale", surLocale);
    };
  }, [charger]);

  const decider = async (c: CommandeEnAttente, confirmer: boolean) => {
    setEnCours(c.id);
    try {
      const d = confirmer ? await fileApi.confirmer(c.id) : await fileApi.refuser(c.id);
      notifier(
        d.statut === "executee"
          ? `« ${c.libelle} » exécuté.`
          : d.statut === "refusee"
            ? `« ${c.libelle} » refusé : rien n'a été exécuté.`
            : `« ${c.libelle} » a échoué : ${d.resultat.slice(0, 200)}`,
        d.statut === "echouee" ? "erreur" : "succes",
      );
      await charger();
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setEnCours(null);
    }
  };

  const envoyer = async () => {
    const n = await fileApi.vider();
    setLocale(fileApi.locale());
    if (n > 0) notifier(`${n} geste(s) envoyé(s) à ta machine.`, "succes");
    await charger();
  };

  const visibles = (commandes ?? []).filter((c) => toutes || c.projet_id === projetId);
  const attente = visibles.filter((c) => c.statut === "a-confirmer");
  const decidees = visibles.filter((c) => c.statut !== "a-confirmer");
  const ailleurs = (commandes ?? []).filter(
    (c) => c.statut === "a-confirmer" && c.projet_id !== projetId,
  ).length;

  return (
    <Pile>
      <Bloc>
        <div className="flex flex-wrap items-center gap-2">
          <h4 className="text-sm font-semibold text-fg">File d'attente</h4>
          {attente.length > 0 && (
            <Badge color="warning" size="sm">
              {attente.length} à confirmer
            </Badge>
          )}
          <span className="ml-auto flex items-center gap-2 max-md:ml-0 max-md:basis-full">
            <Button color="light" size="xs" onClick={() => setToutes((t) => !t)}>
              {toutes ? "Ce projet seulement" : `Tous les projets${ailleurs > 0 ? ` (+${ailleurs})` : ""}`}
            </Button>
            <Button color="light" size="xs" onClick={() => void charger()}>
              <RefreshCw className="mr-1 h-3.5 w-3.5" />
              Relire
            </Button>
          </span>
        </div>
        <p className="mt-2 text-xs text-muted">
          {machine
            ? "Les gestes faits depuis un téléphone jumelé (lancer, committer, pousser, ouvrir un terminal…). Rien ne s'exécute sans ton clic ; chacun montre exactement ce qui sera lancé."
            : "Ce que tu as fait ici et qui demande ta machine. Il attend que tu le confirmes devant elle — ce téléphone ne l'exécute jamais lui-même."}
        </p>
      </Bloc>

      {locale.length > 0 && (
        <Bloc>
          <div className="mb-2 flex items-center gap-2">
            <CloudOff className="h-4 w-4 text-amber-600" />
            <h4 className="text-sm font-semibold text-fg">
              Sur cet appareil, hors connexion ({locale.length})
            </h4>
            <Button color="indigo" size="xs" className="ml-auto" onClick={() => void envoyer()}>
              <Send className="mr-1 h-3.5 w-3.5" />
              Envoyer maintenant
            </Button>
          </div>
          <ul className="divide-y divide-bord text-sm">
            {locale.map((g) => (
              <li key={g.garde_le} className="flex items-center gap-2 py-2">
                <span className="min-w-0 flex-1 truncate text-fg">{g.geste.action}</span>
                <span className="shrink-0 text-xs text-muted">{depuis(g.garde_le)}</span>
                <button
                  type="button"
                  onClick={() => fileApi.retirerLocale(g.garde_le)}
                  title="Retirer sans l'envoyer"
                  aria-label="Retirer sans l'envoyer"
                  className="rounded p-1 text-muted hover:bg-fg/10 hover:text-fg"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </li>
            ))}
          </ul>
        </Bloc>
      )}

      <Bloc>
        <h4 className="mb-2 text-sm font-semibold text-fg">À confirmer ({attente.length})</h4>
        {commandes === null ? (
          <p className="text-xs text-muted">Chargement…</p>
        ) : attente.length === 0 ? (
          <p className="text-xs text-muted">Rien n'attend.</p>
        ) : (
          <ul className="space-y-3">
            {attente.map((c) => (
              <li key={c.id} className="border border-bord bg-surface p-3">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="min-w-0 flex-1 font-medium text-fg">{c.libelle}</span>
                  <span className="flex items-center gap-1 text-xs text-muted">
                    <Smartphone className="h-3.5 w-3.5" />
                    {c.appareil} · {depuis(c.cree_le)}
                  </span>
                </div>
                <pre className="mt-2 max-w-full overflow-x-auto bg-surface2 p-2 text-[11px] whitespace-pre-wrap text-fg [overflow-wrap:anywhere]">
                  {`${c.commande} (${c.capacite})\n${argumentsLisibles(c.arguments)}`}
                </pre>
                {machine ? (
                  <div className="mt-2 flex justify-end gap-2">
                    <Button color="light" size="xs" disabled={enCours === c.id} onClick={() => void decider(c, false)}>
                      <X className="mr-1 h-3.5 w-3.5" />
                      Refuser
                    </Button>
                    <Button color="indigo" size="xs" disabled={enCours === c.id} onClick={() => void decider(c, true)}>
                      <Check className="mr-1 h-3.5 w-3.5" />
                      Exécuter sur cette machine
                    </Button>
                  </div>
                ) : (
                  <p className="mt-2 text-xs text-muted">À confirmer sur ta machine.</p>
                )}
              </li>
            ))}
          </ul>
        )}
      </Bloc>

      {decidees.length > 0 && (
        <Bloc>
          <h4 className="mb-2 text-sm font-semibold text-fg">Décidées</h4>
          <ul className="divide-y divide-bord text-sm">
            {decidees.map((c) => (
              <li key={c.id} className="py-2">
                <div className="flex items-center gap-2">
                  <span className="min-w-0 flex-1 truncate text-fg">{c.libelle}</span>
                  <Badge color={STATUT[c.statut].couleur} size="sm">
                    {STATUT[c.statut].libelle}
                  </Badge>
                  <span className="shrink-0 text-xs text-muted">{depuis(c.decide_le ?? c.cree_le)}</span>
                </div>
                {c.resultat && (
                  <details className="mt-1">
                    <summary className="cursor-pointer text-xs text-muted">Résultat</summary>
                    <pre className="mt-1 max-h-48 overflow-auto bg-surface2 p-2 text-[11px] whitespace-pre-wrap text-fg">
                      {c.resultat}
                    </pre>
                  </details>
                )}
              </li>
            ))}
          </ul>
        </Bloc>
      )}
    </Pile>
  );
}

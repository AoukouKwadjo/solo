import { useEffect, useMemo, useRef, useState } from "react";
import { Square, SquareTerminal, X } from "lucide-react";

import { Button } from "../../components/ui";
import { terminalApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import { usePanneauTerminal, useTerminalStore } from "../../stores/terminal";
import type { LigneTerminal, SessionTerminal } from "../../types";
import { usePageActive } from "../windows/page-active";

/** Toutes les ~0,7 s : assez vif pour suivre une installation, assez lent pour
 *  ne pas occuper l'agent. On ne lit que si le panneau est visible. */
const RYTHME_MS = 700;

/** Une session appartient au projet si elle tourne dans son dossier. */
function duProjet(s: SessionTerminal, chemin: string): boolean {
  const norme = (c: string) => c.replace(/[/\\]+/g, "/").replace(/\/$/, "").toLowerCase();
  return s.cwd != null && norme(s.cwd).startsWith(norme(chemin));
}

const PASTILLE: Record<SessionTerminal["etat"], string> = {
  encours: "animate-pulse bg-sky-400",
  terminee: "bg-emerald-400",
  arretee: "bg-zinc-400",
  echec: "bg-rose-500",
};

function libelleEtat(s: SessionTerminal): string {
  switch (s.etat) {
    case "encours":
      return "en cours";
    case "terminee":
      return s.code === 0 ? "terminée" : `échec (code ${s.code})`;
    case "arretee":
      return "arrêtée";
    case "echec":
      return `n'a pas démarré : ${s.message}`;
  }
}

function pastille(s: SessionTerminal): string {
  return s.etat === "terminee" && s.code !== 0 ? PASTILLE.echec : PASTILLE[s.etat];
}

/** Le panneau Exécution : un terminal, un onglet par session du projet, qui
 *  suit en temps réel la sortie de ce que les boutons « Lancer » ont démarré. */
export function TerminalExecution({ projetId, chemin }: { projetId: number; chemin: string }) {
  const { actif } = usePanneauTerminal(projetId);
  const choisir = useTerminalStore((s) => s.choisir);
  const notifier = useNotificationsStore((s) => s.notifier);
  const pageActive = usePageActive();

  const [sessions, setSessions] = useState<SessionTerminal[]>([]);
  // Les lignes déjà reçues, par session : changer d'onglet ne relit pas tout.
  const cache = useRef(new Map<number, { lignes: LigneTerminal[]; suivant: number }>());
  const [, rafraichir] = useState(0);

  const miennes = useMemo(() => sessions.filter((s) => duProjet(s, chemin)), [sessions, chemin]);
  const courante = miennes.find((s) => s.id === actif) ?? miennes[miennes.length - 1];

  useEffect(() => {
    if (!pageActive) return;
    let vivant = true;
    const tour = async () => {
      try {
        const liste = await terminalApi.lister();
        if (!vivant) return;
        setSessions(liste);
        const id = courante?.id;
        if (id != null && liste.some((s) => s.id === id)) {
          const c = cache.current.get(id) ?? { lignes: [], suivant: 0 };
          const l = await terminalApi.lire(id, c.suivant);
          if (!vivant) return;
          if (l.lignes.length > 0) {
            // Même borne que l'agent : on ne garde pas plus que lui.
            const lignes = [...c.lignes, ...l.lignes].slice(-5000);
            cache.current.set(id, { lignes, suivant: l.suivant });
            rafraichir((n) => n + 1);
          }
        }
      } catch {
        /* agent momentanément injoignable : le tour suivant réessaie */
      }
    };
    void tour();
    const t = setInterval(() => void tour(), RYTHME_MS);
    return () => {
      vivant = false;
      clearInterval(t);
    };
  }, [pageActive, courante?.id]);

  // Défile avec la sortie, sauf si on est remonté lire plus haut.
  const zone = useRef<HTMLDivElement>(null);
  const collee = useRef(true);
  const lignes = courante ? (cache.current.get(courante.id)?.lignes ?? []) : [];
  useEffect(() => {
    const z = zone.current;
    if (z && collee.current) z.scrollTop = z.scrollHeight;
  }, [lignes.length, courante?.id]);

  const fermer = (s: SessionTerminal) => {
    terminalApi
      .fermer(s.id)
      .then(() => {
        cache.current.delete(s.id);
        setSessions((l) => l.filter((x) => x.id !== s.id));
        if (actif === s.id) choisir(projetId, null);
      })
      .catch((e) => notifier(String(e), "erreur"));
  };
  const arreter = (s: SessionTerminal) =>
    terminalApi.arreter(s.id).catch((e) => notifier(String(e), "erreur"));

  if (miennes.length === 0) {
    return (
      <div className="flex items-center gap-3 rounded-lg bg-zinc-950 px-4 py-6 text-sm text-zinc-400">
        <SquareTerminal className="h-5 w-5 shrink-0" />
        Aucune exécution pour ce projet. Les commandes lancées depuis cet onglet
        s'afficheront ici, une par onglet, en temps réel.
      </div>
    );
  }

  return (
    <div className="overflow-hidden rounded-lg border border-zinc-800 bg-zinc-950">
      <div className="flex overflow-x-auto border-b border-zinc-800 bg-zinc-900">
        {miennes.map((s) => {
          const choisie = s.id === courante?.id;
          return (
            <div
              key={s.id}
              className={`group flex shrink-0 items-center gap-2 border-r border-zinc-800 px-3 py-2 text-xs ${
                choisie ? "bg-zinc-950 text-zinc-100" : "text-zinc-400 hover:bg-zinc-800"
              }`}
            >
              <button
                type="button"
                onClick={() => choisir(projetId, s.id)}
                className="flex max-w-56 items-center gap-2"
                title={s.commande}
              >
                <span className={`h-2 w-2 shrink-0 rounded-full ${pastille(s)}`} />
                <span className="truncate">{s.titre}</span>
              </button>
              <button
                type="button"
                onClick={() => fermer(s)}
                title={s.etat === "encours" ? "Arrêter et fermer" : "Fermer"}
                className="text-zinc-500 hover:text-zinc-100"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          );
        })}
      </div>

      {courante && (
        <>
          <div className="flex flex-wrap items-center gap-2 border-b border-zinc-800 px-3 py-1.5 text-[11px] text-zinc-400">
            <span className={`h-2 w-2 rounded-full ${pastille(courante)}`} />
            <span>{libelleEtat(courante)}</span>
            <code className="min-w-0 flex-1 truncate text-zinc-500" title={courante.cwd ?? ""}>
              {courante.cwd}
            </code>
            {courante.etat === "encours" && (
              <Button color="red" size="xs" onClick={() => void arreter(courante)}>
                <Square className="mr-1 h-3 w-3" />
                Arrêter
              </Button>
            )}
          </div>
          <div
            ref={zone}
            onScroll={(e) => {
              const z = e.currentTarget;
              collee.current = z.scrollHeight - z.scrollTop - z.clientHeight < 24;
            }}
            className="h-80 overflow-auto px-3 py-2 font-mono text-[12px] leading-relaxed"
          >
            {lignes.map((l) => (
              <div
                key={l.rang}
                className={`break-all whitespace-pre-wrap ${
                  l.flux === "erreur"
                    ? "text-rose-300"
                    : l.flux === "info"
                      ? "text-sky-300"
                      : "text-zinc-200"
                }`}
              >
                {l.texte || " "}
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

/** Le bouton « Exécution » posé à côté de chaque « Lancer » : ouvre le panneau,
 *  sur la session de cette commande si elle a déjà été lancée. */
export function BoutonExecution({
  projetId,
  session,
  taille = "xs",
}: {
  projetId: number;
  session?: number | null;
  /** `sm` dans l'en-tête de l'onglet, à côté des autres grands boutons. */
  taille?: "xs" | "sm";
}) {
  const montrer = useTerminalStore((s) => s.montrer);
  return (
    <Button
      color="light"
      size={taille}
      onClick={() => montrer(projetId, session)}
      title="Voir l'exécution en temps réel"
    >
      <SquareTerminal className={taille === "sm" ? "mr-1.5 h-4 w-4" : "mr-1 h-3.5 w-3.5"} />
      Exécution
    </Button>
  );
}

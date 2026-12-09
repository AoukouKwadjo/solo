import { useEffect, useState } from "react";

import { runnerApi } from "../../../lib/bridge-api";
import { surMachine } from "../../../lib/mode-client";

type P = Record<string, unknown>;
const s = (v: unknown, d = ""): string => (typeof v === "string" ? v : d);

type Etat = "encours" | "ok" | "ko" | "erreur" | "bureau";

/** Runner-element : exécute une commande de vérification au rendu (read-only,
 *  ex. « rustc --version ») et affiche un badge présent/absent. La connaissance
 *  décrit QUOI vérifier ; Solo l'exécute via le runner — aucune IA. */
export function Verification({ props, cwd }: { props: P; cwd?: string }) {
  const cmd = s(props.cmd);
  const label = s(props.label) || cmd;
  const attendu = s(props.attendu);
  // Le mobile n'exécute rien sur la machine : la vérification attend le bureau.
  const [etat, setEtat] = useState<Etat>(surMachine() ? "encours" : "bureau");

  useEffect(() => {
    if (!surMachine()) return;
    if (cmd === "") {
      setEtat("erreur");
      return;
    }
    let annule = false;
    runnerApi
      .executer(cmd, cwd)
      .then((r) => {
        if (annule) return;
        const ok = r.code === 0 && (attendu === "" || r.stdout.includes(attendu));
        setEtat(ok ? "ok" : "ko");
      })
      .catch(() => {
        if (!annule) setEtat("erreur");
      });
    return () => {
      annule = true;
    };
  }, [cmd, attendu, cwd]);

  const pastille =
    etat === "ok"
      ? "bg-emerald-400"
      : etat === "encours"
        ? "animate-pulse bg-zinc-400"
        : etat === "bureau"
          ? "bg-zinc-300"
          : "bg-rose-400";
  const texte =
    etat === "ok"
      ? "présent"
      : etat === "encours"
        ? "vérification…"
        : etat === "ko"
          ? "absent"
          : etat === "bureau"
            ? "vérifiable depuis le bureau"
            : "erreur";

  return (
    <div className="inline-flex items-center gap-2 rounded-lg border border-bord bg-surface2 px-3 py-1.5 text-sm">
      <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${pastille}`} />
      <span className="text-fg">{label}</span>
      <span className="text-xs text-muted">{texte}</span>
    </div>
  );
}

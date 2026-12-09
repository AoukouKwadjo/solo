import { useState } from "react";
import { QrCode, Smartphone } from "lucide-react";

import { jumelageNatif } from "../lib/bridge-api";
import { useJumelageStore } from "../stores/jumelage";

/** L'écran que l'app du téléphone montre tant qu'elle ne sait pas quel agent
 *  joindre : scanner le QR code de « Mes appareils », ou coller son adresse.
 *
 *  ```
 *  ┌──────────────────────────────┐
 *  │            📱                │
 *  │   Jumeler ce téléphone       │
 *  │   1. Tailscale des deux côtés│
 *  │   2. Solo › Mes appareils    │
 *  │  [ ▣ Scanner le QR code ]    │
 *  │  ─────── ou ───────          │
 *  │  [ http://100.…      ] [OK]  │
 *  └──────────────────────────────┘
 *  ```
 *
 *  Le même QR code que la PWA ouvre avec l'appareil photo : rien de nouveau à
 *  apprendre côté machine. */
export function EcranJumelage() {
  const definir = useJumelageStore((s) => s.definir);
  const [adresse, setAdresse] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);
  const [encours, setEncours] = useState(false);

  const ranger = async (texte: string) => {
    setErreur(null);
    setEncours(true);
    try {
      definir(await jumelageNatif.jumeler(texte));
    } catch (e) {
      setErreur(String(e));
    } finally {
      setEncours(false);
    }
  };

  const scanner = async () => {
    setErreur(null);
    try {
      await ranger(await jumelageNatif.scanner());
    } catch (e) {
      setErreur(String(e));
    }
  };

  return (
    <div className="flex min-h-dvh flex-col items-center justify-center bg-bg px-6 pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] text-fg">
      <div className="w-full max-w-sm space-y-6">
        <div className="flex flex-col items-center gap-3 text-center">
          <span className="arrondi flex h-16 w-16 items-center justify-center rounded-2xl bg-indigo-600 text-white">
            <Smartphone className="h-8 w-8" />
          </span>
          <h1 className="text-xl font-semibold">Jumeler ce téléphone</h1>
          <p className="text-sm text-muted">
            Solo consulte tes projets sur ta machine, par ton réseau privé Tailscale.
          </p>
        </div>

        <ol className="space-y-2 text-sm text-muted">
          <li>
            <span className="font-semibold text-fg">1.</span> Tailscale actif sur la machine et
            sur ce téléphone, avec le même compte.
          </li>
          <li>
            <span className="font-semibold text-fg">2.</span> Dans Solo, sur la machine : clic
            droit sur le fond › <span className="font-medium text-fg">Mes appareils</span> ›
            Afficher le QR code.
          </li>
        </ol>

        <button
          type="button"
          onClick={() => void scanner()}
          disabled={encours}
          className="arrondi flex w-full items-center justify-center gap-2 rounded-full bg-indigo-600 px-4 py-3 text-sm font-semibold text-white transition active:scale-[0.98] disabled:opacity-60"
        >
          <QrCode className="h-5 w-5" />
          Scanner le QR code
        </button>

        <div className="flex items-center gap-3 text-xs text-muted">
          <span className="h-px flex-1 bg-bord" />
          ou colle son adresse
          <span className="h-px flex-1 bg-bord" />
        </div>

        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (adresse.trim()) void ranger(adresse);
          }}
        >
          <input
            value={adresse}
            onChange={(e) => setAdresse(e.target.value)}
            placeholder="http://100.…:47821/mobile.html#jumelage=…"
            aria-label="Adresse du QR code"
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            className="arrondi min-w-0 flex-1 rounded-full border border-bord bg-surface px-4 py-2 text-sm text-fg outline-none focus:border-indigo-500"
          />
          <button
            type="submit"
            disabled={encours || !adresse.trim()}
            className="arrondi rounded-full border border-bord px-4 py-2 text-sm font-medium text-fg disabled:opacity-50"
          >
            OK
          </button>
        </form>

        {erreur && (
          <p className="border border-rose-300 bg-rose-50 p-3 text-xs text-rose-900 dark:border-rose-800 dark:bg-rose-950 dark:text-rose-200">
            {erreur.replace(/^Error: /, "")}
          </p>
        )}
      </div>
    </div>
  );
}

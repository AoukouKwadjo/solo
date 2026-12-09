import { useState } from "react";

import { scanApi } from "../../lib/bridge-api";
import { choisirChemin } from "../../lib/choisir-chemin";
import { useCapacitesStore } from "../../stores/capacites";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import type { ProjetDetecte } from "../../types";

const champClass =
  "flex-1 rounded-md border border-bord bg-surface2 px-3 py-2 text-sm text-fg placeholder:text-muted focus:border-indigo-400 focus:outline-none";

/** Fenêtre « Scanner un répertoire » : détecte des projets, l'utilisateur valide
 *  ceux à importer (décision « scan proposé + validation »). */
export function ScanView() {
  // Troisième issue de `archi-capacites` : si ni le client ni l'agent ne savent
  // choisir un chemin, le bouton ne doit pas exister plutôt qu'échouer au clic.
  const peutChoisir =
    useCapacitesStore((s) => s.issue("choisir-chemin")) !== "masquer";
  const [racine, setRacine] = useState("");
  const [detectes, setDetectes] = useState<ProjetDetecte[]>([]);
  const [selection, setSelection] = useState<Set<string>>(new Set());
  const [renoms, setRenoms] = useState<Record<string, string>>({});
  const [scanne, setScanne] = useState(false);
  const [enCours, setEnCours] = useState(false);
  const notifier = useNotificationsStore((s) => s.notifier);
  const chargerProjets = useProjetsStore((s) => s.charger);

  const appliquerDetectes = (d: ProjetDetecte[]) => {
    setDetectes(d);
    setSelection(new Set(d.filter((p) => !p.deja_gere).map((p) => p.chemin)));
    setRenoms({});
    setScanne(true);
  };

  /** Nom retenu pour un projet (renommage éventuel avant import). */
  const nomDe = (p: ProjetDetecte) => renoms[p.chemin] ?? p.nom;
  const renommer = (chemin: string, nom: string) =>
    setRenoms((r) => ({ ...r, [chemin]: nom }));

  // (Dé)sélection groupée — uniquement les projets non déjà gérés.
  const importables = detectes.filter((p) => !p.deja_gere);
  const toutSelectionner = () =>
    setSelection(new Set(importables.map((p) => p.chemin)));
  const toutDeselectionner = () => setSelection(new Set());

  const scannerChemin = (r: string) => {
    if (r.trim() === "") return;
    setEnCours(true);
    // Un geste : depuis un appareil, le scan est proposé à la machine.
    scanApi
      .scanner(r.trim(), { action: `Scanner ${r.trim()}` })
      .then(appliquerDetectes)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setEnCours(false));
  };

  const scanner = () => scannerChemin(racine);

  const parcourir = () => {
    choisirChemin({ titre: "Répertoire à scanner", dossier: true })
      .then((dossier) => {
        if (typeof dossier === "string") {
          setRacine(dossier);
          scannerChemin(dossier);
        }
      })
      .catch((e) => notifier(String(e), "erreur"));
  };

  const toggle = (chemin: string) =>
    setSelection((s) => {
      const n = new Set(s);
      if (n.has(chemin)) n.delete(chemin);
      else n.add(chemin);
      return n;
    });

  const aImporter = detectes.filter(
    (p) => selection.has(p.chemin) && !p.deja_gere,
  );

  const importer = () => {
    if (aImporter.length === 0) return;
    setEnCours(true);
    scanApi
      .importer(
        aImporter.map((p) => ({
          nom: nomDe(p).trim() || p.nom,
          chemin: p.chemin,
          type: p.type,
        })),
      )
      .then((n) => {
        notifier(`${n} projet(s) importé(s).`, "succes");
        return chargerProjets();
      })
      .then(() => scanApi.scanner(racine.trim()))
      .then(appliquerDetectes)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setEnCours(false));
  };

  return (
    <div className="flex h-full flex-col overflow-hidden p-6">
      <div className="mb-4 flex gap-2">
        <input
          className={champClass}
          placeholder="Répertoire racine à scanner (ex : C:\\Users\\aaa\\Documents)"
          value={racine}
          autoFocus
          onChange={(e) => setRacine(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") scanner();
          }}
        />
        {peutChoisir && (
          <button
            type="button"
            onClick={parcourir}
            className="rounded-md border border-bord px-3 py-2 text-sm text-fg/90 transition hover:bg-fg/10"
          >
            Parcourir…
          </button>
        )}
        <button
          type="button"
          onClick={scanner}
          disabled={enCours}
          className="rounded-md bg-indigo-500 px-4 py-2 text-sm font-medium text-white transition hover:bg-indigo-400 disabled:opacity-50"
        >
          Scanner
        </button>
      </div>

      {!scanne ? (
        <p className="text-sm text-muted">
          Indique un répertoire puis lance le scan. Les sous-dossiers contenant un
          marqueur (`.git`, `package.json`, `Cargo.toml`, `composer.json`,
          `.claude`…) sont proposés.
        </p>
      ) : detectes.length === 0 ? (
        <p className="text-sm text-muted">Aucun projet détecté dans ce dossier.</p>
      ) : (
        <>
          <div className="mb-2 flex items-center justify-between text-xs text-muted">
            <span>
              {detectes.length} détecté(s) · {aImporter.length} sélectionné(s)
            </span>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={toutSelectionner}
                disabled={importables.length === 0}
                className="rounded px-2 py-1 transition hover:bg-fg/10 disabled:opacity-40"
              >
                Tout sélectionner
              </button>
              <button
                type="button"
                onClick={toutDeselectionner}
                disabled={selection.size === 0}
                className="rounded px-2 py-1 transition hover:bg-fg/10 disabled:opacity-40"
              >
                Tout désélectionner
              </button>
            </div>
          </div>
          <ul className="flex-1 space-y-1 overflow-auto">
            {detectes.map((p) => (
              <li
                key={p.chemin}
                className="flex items-center gap-3 rounded-md border border-bord bg-surface2 px-3 py-2"
              >
                <input
                  type="checkbox"
                  checked={selection.has(p.chemin)}
                  disabled={p.deja_gere}
                  onChange={() => toggle(p.chemin)}
                />
                <div className="min-w-0 flex-1">
                  <input
                    className="w-full bg-transparent text-sm font-medium text-fg focus:outline-none disabled:opacity-60"
                    value={nomDe(p)}
                    disabled={p.deja_gere}
                    aria-label="Nom du projet"
                    onChange={(e) => renommer(p.chemin, e.target.value)}
                  />
                  <div className="truncate text-xs text-muted">{p.chemin}</div>
                </div>
                {p.a_solo && (
                  <span className="rounded-full bg-emerald-500/20 px-2 py-0.5 text-xs text-emerald-300">
                    .solo
                  </span>
                )}
                {p.type && (
                  <span className="rounded-full bg-indigo-500/20 px-2 py-0.5 text-xs text-indigo-300">
                    {p.type}
                  </span>
                )}
                {p.deja_gere && (
                  <span className="text-xs text-emerald-400">déjà géré</span>
                )}
              </li>
            ))}
          </ul>
          <div className="mt-4 flex justify-end">
            <button
              type="button"
              onClick={importer}
              disabled={enCours || aImporter.length === 0}
              className="rounded-md bg-indigo-500 px-4 py-2 text-sm font-medium text-white transition hover:bg-indigo-400 disabled:opacity-50"
            >
              Importer{aImporter.length > 0 ? ` (${aImporter.length})` : ""}
            </button>
          </div>
        </>
      )}
    </div>
  );
}

// Sélecteur de chemin **déporté** : l'interface n'a pas de sélecteur natif
// (onglet de navigateur), mais l'agent est sur la machine et sait lister ses
// dossiers. C'est la deuxième des trois issues de `archi-capacites` — celle qui
// évite d'avoir à masquer une fonctionnalité entière.
//
// Monté une seule fois, à la racine : il sert toutes les demandes déposées par
// `choisirChemin()`.

import { useCallback, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { ChevronUp, File, Folder, HardDrive, X } from "lucide-react";

import { disqueApi } from "../lib/bridge-api";
import { brancherSelecteur, type DemandeChemin } from "../lib/choisir-chemin";
import type { Parcours } from "../types";
import { TuileErreur } from "./TuileErreur";

export function SelecteurChemin() {
  const [demande, setDemande] = useState<DemandeChemin | null>(null);
  const [parcours, setParcours] = useState<Parcours | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const [enCours, setEnCours] = useState(false);

  useEffect(() => {
    brancherSelecteur(setDemande);
    return () => brancherSelecteur(null);
  }, []);

  const options = demande?.options;

  const naviguer = useCallback(
    (chemin: string | null) => {
      if (!options) return;
      setEnCours(true);
      setErreur(null);
      disqueApi
        .parcourir(chemin, {
          dossiersSeulement: options.dossier ?? false,
          extensions: options.extensions ?? [],
        })
        .then(setParcours)
        .catch((e) => setErreur(String(e)))
        .finally(() => setEnCours(false));
    },
    [options],
  );

  // Nouvelle demande : on repart des racines.
  useEffect(() => {
    if (!demande) return;
    setParcours(null);
    naviguer(null);
  }, [demande, naviguer]);

  const fermer = useCallback(
    (chemin: string | null) => {
      demande?.resoudre(chemin);
      setDemande(null);
      setParcours(null);
      setErreur(null);
    },
    [demande],
  );

  useEffect(() => {
    if (!demande) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") fermer(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [demande, fermer]);

  if (!demande || !options) return null;

  const racines = !parcours?.chemin;

  return createPortal(
    <div className="fixed inset-0 z-200 flex items-center justify-center p-6">
      <div className="absolute inset-0 bg-black/40" onClick={() => fermer(null)} />

      <div className="relative flex h-[32rem] w-full max-w-2xl flex-col border border-bord bg-surface shadow-2xl backdrop-blur-md">
        <div className="flex items-center justify-between border-b border-bord px-5 py-3">
          <div className="min-w-0">
            <p className="truncate text-sm font-medium">{options.titre}</p>
            <p className="truncate text-xs opacity-60">
              {racines ? "Cet ordinateur" : parcours?.chemin}
            </p>
          </div>
          <button
            type="button"
            onClick={() => fermer(null)}
            className="shrink-0 p-1 opacity-60 hover:opacity-100"
            aria-label="Fermer"
          >
            <X size={16} />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-2 py-2">
          {erreur && (
            <TuileErreur
              erreur={erreur}
              titre="Lecture du dossier impossible"
              compacte
              className="mx-1 mb-2"
            />
          )}
          {enCours && !parcours && (
            <p className="px-3 py-2 text-xs opacity-60">Lecture du disque…</p>
          )}

          {!racines && (
            <button
              type="button"
              onClick={() => naviguer(parcours?.parent ?? null)}
              className="flex w-full items-center gap-2 px-3 py-2 text-left text-sm hover:bg-bord/40"
            >
              <ChevronUp size={16} className="opacity-60" />
              <span className="opacity-70">Dossier parent</span>
            </button>
          )}

          {parcours?.entrees.map((entree) => (
            <button
              key={entree.chemin}
              type="button"
              onClick={() =>
                entree.dossier ? naviguer(entree.chemin) : fermer(entree.chemin)
              }
              onDoubleClick={() => !entree.dossier && fermer(entree.chemin)}
              className="flex w-full items-center gap-2 px-3 py-2 text-left text-sm hover:bg-bord/40"
            >
              {racines ? (
                <HardDrive size={16} className="shrink-0 opacity-60" />
              ) : entree.dossier ? (
                <Folder size={16} className="shrink-0 opacity-60" />
              ) : (
                <File size={16} className="shrink-0 opacity-40" />
              )}
              <span className="truncate">{entree.nom}</span>
            </button>
          ))}

          {parcours && !enCours && parcours.entrees.length === 0 && (
            <p className="px-3 py-2 text-xs opacity-60">Dossier vide.</p>
          )}
        </div>

        <div className="flex items-center justify-between gap-3 border-t border-bord px-5 py-3">
          <p className="truncate text-xs opacity-60">
            {options.dossier
              ? "Choisis un dossier, puis valide."
              : "Clique un fichier pour le choisir."}
          </p>
          <div className="flex shrink-0 gap-2">
            <button
              type="button"
              onClick={() => fermer(null)}
              className="border border-bord px-3 py-1.5 text-xs hover:bg-bord/40"
            >
              Annuler
            </button>
            {/* Valider n'a de sens que pour un dossier : un fichier se choisit
                en cliquant dessus. */}
            {options.dossier && (
              <button
                type="button"
                disabled={racines}
                onClick={() => fermer(parcours?.chemin ?? null)}
                className="border border-bord bg-bord/40 px-3 py-1.5 text-xs disabled:opacity-40 hover:bg-bord/60"
              >
                Choisir ce dossier
              </button>
            )}
          </div>
        </div>
      </div>
    </div>,
    document.body,
  );
}

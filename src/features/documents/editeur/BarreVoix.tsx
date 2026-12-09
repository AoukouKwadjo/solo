import { CircleHelp, Mic, Square, X } from "lucide-react";

import { Popover, PopoverTrigger } from "../../../components/ui";
import { ContenuAide } from "./BarreMiseEnForme";
import type { EcouteVoix } from "./useEcouteVoix";

/** La bande d'écoute, sous la barre de mise en forme, tant que la
 *  reconnaissance d'Android sert :
 *
 *  ```
 *  ┌ ● [Écriture|Commande]  « rangée trois quatre dans… »   ?  ■ ┐
 *  │ Supprimer le bloc sdx1 ?        [Confirmer]  [Garder]        │ ← dit « oui » / « non »
 *  └──────────────────────────────────────────────────────────────┘
 *  ```
 *
 *  Ce qu'Android entend s'affiche pendant qu'on parle ; ce que Solo en a fait
 *  (ou n'a pas compris) reste jusqu'à la phrase suivante. */
export function BarreVoix({
  voix,
  dictee,
  onDictee,
}: {
  voix: EcouteVoix;
  dictee: boolean;
  onDictee: (actif: boolean) => void;
}) {
  if (!voix.disponible || (!voix.actif && !voix.retour && !voix.attente)) return null;
  const { retour } = voix;
  const couleur =
    retour?.genre === "erreur"
      ? "text-rose-600 dark:text-rose-400"
      : retour?.genre === "incompris"
        ? "text-amber-700 dark:text-amber-300"
        : retour?.genre === "ok"
          ? "text-emerald-700 dark:text-emerald-400"
          : "text-muted";
  const segment = (m: "ecriture" | "commande", libelle: string) => (
    <button
      type="button"
      onClick={() => voix.choisirMode(m)}
      className={`rounded-full px-2.5 py-1 ${voix.mode === m ? "bg-surface text-fg shadow-sm" : "text-muted"}`}
    >
      {libelle}
    </button>
  );

  return (
    // `onMouseDown` retient le focus : toucher la bande ne ferme pas le clavier.
    <div className="border-b border-bord bg-surface2 px-2 py-1.5 text-sm" onMouseDown={(e) => e.preventDefault()}>
      <div className="flex items-center gap-2">
        <span
          className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-full ${
            voix.actif ? "bg-rose-500 text-white" : "bg-fg/10 text-muted"
          } ${voix.actif && voix.pret ? "animate-pulse" : ""}`}
          title={voix.actif ? (voix.pret ? "J'écoute" : "Démarrage…") : "Écoute arrêtée"}
        >
          <Mic className="h-3.5 w-3.5" />
        </span>
        <div className="flex shrink-0 rounded-full bg-fg/10 p-0.5 text-xs">
          {segment("ecriture", "Écriture")}
          {segment("commande", "Commande")}
        </div>
        <p className={`min-w-0 flex-1 truncate text-xs ${voix.partiel ? "italic text-fg" : couleur}`}>
          {voix.partiel
            ? `« ${voix.partiel} »`
            : (retour?.texte ?? (voix.actif ? (voix.mode === "commande" ? "Dis une commande…" : "Dicte…") : ""))}
        </p>
        <Popover>
          <PopoverTrigger asChild>
            <button type="button" className="shrink-0 rounded p-1 text-muted hover:bg-fg/10" title="Ce qu'on peut dire">
              <CircleHelp className="h-4 w-4" />
            </button>
          </PopoverTrigger>
          <ContenuAide dictee={dictee} onDictee={onDictee} voix />
        </Popover>
        <button
          type="button"
          onClick={voix.actif ? voix.arreter : voix.basculer}
          className="shrink-0 rounded p-1 text-muted hover:bg-fg/10"
          title={voix.actif ? "Arrêter l'écoute" : "Reprendre l'écoute"}
        >
          {voix.actif ? <Square className="h-4 w-4" /> : <Mic className="h-4 w-4" />}
        </button>
      </div>
      {voix.attente && (
        <div className="mt-1.5 flex flex-wrap items-center gap-2 rounded-md bg-amber-500/15 px-2 py-1.5">
          <span className="min-w-0 flex-1 font-medium text-amber-800 max-md:basis-full dark:text-amber-200">
            {voix.attente.resume} ? <span className="font-normal opacity-80">Dis « oui » ou « non ».</span>
          </span>
          <button
            type="button"
            onClick={voix.confirmer}
            className="rounded-md bg-rose-600 px-3 py-1 text-xs font-semibold text-white"
          >
            Confirmer
          </button>
          <button
            type="button"
            onClick={voix.refuser}
            className="flex items-center gap-1 rounded-md bg-surface px-3 py-1 text-xs text-fg"
          >
            <X className="h-3.5 w-3.5" />
            Garder
          </button>
        </div>
      )}
    </div>
  );
}

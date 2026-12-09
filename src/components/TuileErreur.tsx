import { useState } from "react";
import { AlertTriangle, Check, Copy, RotateCcw, X } from "lucide-react";

/**
 * Le message lisible d'une erreur, quelle que soit sa forme. `String(e)` donne
 * « Error: … » pour une Error et « [object Object] » pour un objet : ni l'un ni
 * l'autre ne se lit.
 */
export function messageErreur(e: unknown): string {
  if (e instanceof Error) return e.message;
  if (typeof e === "string") return e.replace(/^Error:\s*/, "");
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

interface Props {
  /** L'erreur brute (Error, chaîne, objet) : elle est normalisée ici. */
  erreur: unknown;
  /** Ce qui a échoué, du point de vue de l'utilisateur. */
  titre?: string;
  /** Version resserrée, pour une carte ou une ligne de formulaire. */
  compacte?: boolean;
  onFermer?: () => void;
  onReessayer?: () => void;
  className?: string;
}

/**
 * La tuile d'erreur standard de Solo.
 *
 * Deux exigences guident sa forme : être **lisible dans les deux thèmes** (le
 * texte est en `text-fg`, seul l'accent est rouge), et laisser **sélectionner et
 * copier** le message — c'est lui qu'on recolle dans un ticket ou à Claude. C'est
 * pourquoi la tuile n'est jamais un bouton : un clic sur le texte doit le
 * sélectionner, pas fermer la tuile.
 */
export function TuileErreur({
  erreur,
  titre = "Erreur",
  compacte = false,
  onFermer,
  onReessayer,
  className = "",
}: Props) {
  const message = messageErreur(erreur);
  const [copie, setCopie] = useState(false);

  const copier = () => {
    void navigator.clipboard
      .writeText(titre ? `${titre} : ${message}` : message)
      .then(() => {
        setCopie(true);
        setTimeout(() => setCopie(false), 1500);
      });
  };

  return (
    <div
      role="alert"
      className={`flex gap-2.5 border border-rose-500/40 border-l-4 border-l-rose-500 bg-surface text-fg shadow-sm ${
        compacte ? "p-2 text-xs" : "p-3 text-sm"
      } ${className}`}
    >
      <AlertTriangle
        className={`shrink-0 text-rose-500 ${compacte ? "mt-px h-3.5 w-3.5" : "mt-0.5 h-4 w-4"}`}
      />
      <div className="min-w-0 flex-1">
        <p className="font-semibold text-rose-600 select-text dark:text-rose-400">{titre}</p>
        <p
          className={`mt-0.5 cursor-text font-mono break-words whitespace-pre-wrap select-text ${
            compacte ? "max-h-24 text-[11px]" : "max-h-48 text-xs"
          } overflow-y-auto`}
        >
          {message}
        </p>
        {onReessayer && (
          <button
            type="button"
            onClick={onReessayer}
            className="mt-2 inline-flex items-center gap-1 text-xs font-medium text-rose-600 hover:underline dark:text-rose-400"
          >
            <RotateCcw className="h-3 w-3" />
            Réessayer
          </button>
        )}
      </div>
      <div className="flex shrink-0 items-start gap-0.5">
        <button
          type="button"
          onClick={copier}
          title="Copier le message"
          aria-label="Copier le message"
          className="p-1 text-muted hover:bg-fg/10 hover:text-fg"
        >
          {copie ? <Check className="h-3.5 w-3.5 text-emerald-500" /> : <Copy className="h-3.5 w-3.5" />}
        </button>
        {onFermer && (
          <button
            type="button"
            onClick={onFermer}
            title="Fermer"
            aria-label="Fermer"
            className="p-1 text-muted hover:bg-fg/10 hover:text-fg"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        )}
      </div>
    </div>
  );
}

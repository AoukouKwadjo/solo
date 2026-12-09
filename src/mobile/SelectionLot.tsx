import { useMemo, useState, type ReactNode } from "react";
import {
  ArchiveRestore,
  Check,
  EllipsisVertical,
  FolderPlus,
  ListChecks,
  Minus,
  Plus,
  RefreshCw,
  Tag,
  Trash2,
  X,
} from "lucide-react";

import { FeuilleBas } from "../components/ChoixFeuille";
import { connaissanceApi } from "../lib/bridge-api";
import { useCorbeilleStore } from "../stores/corbeille";
import { useNotificationsStore } from "../stores/notifications";
import { useProjetsStore } from "../stores/projects";
import type { EtatProjet, ProjetAvecTags } from "../types";
import { construireArbreDossiers, type NoeudDossier } from "../features/projects/dossiers-ui";
import { ETAT_DOT, ETAT_LABEL } from "../features/projects/projet-ui";

/** Applique une même action à chaque projet d'un lot, **un à un** : chaque
 *  mutation recharge le store, et l'agent n'a pas à arbitrer deux écritures du
 *  même projet en même temps. Une erreur n'arrête pas le lot : elle est
 *  comptée, et le message dit combien ont abouti. */
export function useAppliquerLot() {
  const notifier = useNotificationsStore((s) => s.notifier);
  return async (
    projets: ProjetAvecTags[],
    action: (p: ProjetAvecTags) => Promise<unknown>,
    reussi: (n: number) => string,
  ): Promise<void> => {
    let ok = 0;
    let derniere: unknown = null;
    for (const p of projets) {
      try {
        await action(p);
        ok += 1;
      } catch (e) {
        derniere = e;
      }
    }
    if (derniere === null) notifier(reussi(ok), "succes");
    else
      notifier(
        `${ok}/${projets.length} projet${projets.length > 1 ? "s" : ""} traité${ok > 1 ? "s" : ""} — ${String(derniere)}`,
        ok > 0 ? "info" : "erreur",
      );
  };
}

const lot = (n: number) => `${n} projet${n > 1 ? "s" : ""}`;

/** La barre du haut en mode sélection : elle remplace le titre de la liste
 *  tant qu'il y a un lot en cours. */
export function BarreSelection({
  projets,
  visibles,
  onTout,
  onAucun,
  onQuitter,
  onActions,
  corbeille = false,
}: {
  /** Le lot : les projets sélectionnés. */
  projets: ProjetAvecTags[];
  /** Ce que la liste montre (filtre et recherche compris) : « tout » vise ceux-là. */
  visibles: ProjetAvecTags[];
  onTout: () => void;
  onAucun: () => void;
  onQuitter: () => void;
  onActions: (section: "dossiers" | "tout") => void;
  /** La liste montre la corbeille : on n'y fait que restaurer ou supprimer. */
  corbeille?: boolean;
}) {
  const modifier = useProjetsStore((s) => s.modifier);
  const demanderSuppression = useCorbeilleStore((s) => s.demander);
  const appliquer = useAppliquerLot();
  const n = projets.length;
  const ids = new Set(projets.map((p) => p.id));
  const tousVisibles = visibles.length > 0 && visibles.every((p) => ids.has(p.id));

  const bouton =
    "flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-fg active:bg-surface2 disabled:opacity-40";

  return (
    <div className="flex items-center gap-1 px-2 pt-3">
      <button type="button" onClick={onQuitter} aria-label="Quitter la sélection" className={bouton}>
        <X className="h-5 w-5" />
      </button>
      <div className="min-w-0 flex-1 px-1">
        <p className="truncate text-lg font-bold">
          {n === 0 ? "Sélection" : `${n} sélectionné${n > 1 ? "s" : ""}`}
        </p>
        <p className="truncate text-xs text-muted">Touchez un projet pour l'ajouter ou le retirer</p>
      </div>
      <button
        type="button"
        onClick={tousVisibles ? onAucun : onTout}
        aria-label={tousVisibles ? "Tout désélectionner" : "Tout sélectionner"}
        title={tousVisibles ? "Tout désélectionner" : "Tout sélectionner"}
        className={bouton}
      >
        {tousVisibles ? <Minus className="h-5 w-5" /> : <ListChecks className="h-5 w-5" />}
      </button>
      {corbeille ? (
        <>
          <button
            type="button"
            disabled={n === 0}
            onClick={() =>
              void appliquer(projets, (p) => modifier(p.id, { etat: "actif" }), (k) => `${lot(k)} restauré${k > 1 ? "s" : ""}.`).then(
                onQuitter,
              )
            }
            aria-label="Restaurer"
            className={bouton}
          >
            <ArchiveRestore className="h-5 w-5" />
          </button>
          <button
            type="button"
            disabled={n === 0}
            onClick={() => {
              demanderSuppression(projets);
              onQuitter();
            }}
            aria-label="Supprimer définitivement"
            className={`${bouton} text-rose-600 dark:text-rose-400`}
          >
            <Trash2 className="h-5 w-5" />
          </button>
        </>
      ) : (
      <>
      <button
        type="button"
        disabled={n === 0}
        onClick={() => onActions("dossiers")}
        aria-label="Ranger dans un dossier"
        className={bouton}
      >
        <FolderPlus className="h-5 w-5" />
      </button>
      <button
        type="button"
        disabled={n === 0}
        onClick={() =>
          void appliquer(projets, (p) => modifier(p.id, { etat: "archive" }), (k) => `${lot(k)} mis à la corbeille.`).then(
            onQuitter,
          )
        }
        aria-label="Mettre à la corbeille"
        className={bouton}
      >
        <Trash2 className="h-5 w-5" />
      </button>
      <button
        type="button"
        disabled={n === 0}
        onClick={() => onActions("tout")}
        aria-label="Toutes les actions"
        className={bouton}
      >
        <EllipsisVertical className="h-5 w-5" />
      </button>
      </>
      )}
    </div>
  );
}

// La corbeille a son bouton dans la barre : elle n'est pas un état à choisir ici.
const ETATS: EtatProjet[] = ["actif", "en_pause", "termine", "candidat"];

/** Toutes les actions qu'on peut appliquer à plusieurs projets d'un coup :
 *  dossiers, état, tag, relecture de `.solo/`. Rien ici n'agit sur la machine
 *  (ni lancer, ni ouvrir un dossier) : un geste de ce genre se propose projet
 *  par projet, et quarante confirmations n'aideraient personne. */
export function FeuilleActionsLot({
  projets,
  section,
  onFermer,
  onQuitter,
}: {
  projets: ProjetAvecTags[];
  /** « dossiers » : la feuille ne montre que le rangement (bouton rapide). */
  section: "dossiers" | "tout";
  onFermer: () => void;
  /** Après un changement qui sort les projets de la liste (archiver). */
  onQuitter: () => void;
}) {
  const { items, dossiers, modifier, ajouterAuDossier, retirerDuDossier, assignerTag } = useProjetsStore();
  const appliquer = useAppliquerLot();
  const [tag, setTag] = useState("");
  const [occupe, setOccupe] = useState(false);
  const n = projets.length;

  const arbre = useMemo(() => construireArbreDossiers(dossiers), [dossiers]);
  const tagsConnus = useMemo(() => {
    const s = new Set<string>();
    for (const p of items) for (const t of p.tags) s.add(t.libelle);
    return [...s].sort((a, b) => a.localeCompare(b));
  }, [items]);

  const faire = (promesse: Promise<void>, fermer = false) => {
    setOccupe(true);
    void promesse.finally(() => {
      setOccupe(false);
      if (fermer) onFermer();
    });
  };

  /** Un dossier se bascule pour tout le lot : s'il contient déjà chaque projet,
   *  on les en retire ; sinon on y range ceux qui n'y sont pas. */
  const basculerDossier = (d: NoeudDossier) => {
    const dedans = projets.filter((p) => p.dossier_ids.includes(d.id));
    if (dedans.length === n) {
      faire(appliquer(projets, (p) => retirerDuDossier(p.id, d.id), (k) => `${lot(k)} retiré${k > 1 ? "s" : ""} de « ${d.nom} ».`));
    } else {
      const absents = projets.filter((p) => !p.dossier_ids.includes(d.id));
      faire(appliquer(absents, (p) => ajouterAuDossier(p.id, d.id), (k) => `${lot(k)} rangé${k > 1 ? "s" : ""} dans « ${d.nom} ».`));
    }
  };

  const lignesDossiers = (noeuds: NoeudDossier[], profondeur: number): ReactNode[] =>
    noeuds.flatMap((d) => {
      const k = projets.filter((p) => p.dossier_ids.includes(d.id)).length;
      return [
        <button
          key={d.id}
          type="button"
          disabled={occupe}
          onClick={() => basculerDossier(d)}
          style={{ paddingLeft: `${0.75 + profondeur * 1.25}rem` }}
          className="flex w-full items-center gap-3 rounded-xl py-2.5 pr-3 text-left text-sm active:bg-surface2 disabled:opacity-50"
        >
          <span
            className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md border ${
              k === n ? "border-indigo-600 bg-indigo-600 text-white" : k > 0 ? "border-indigo-600 text-indigo-600" : "border-bord"
            }`}
          >
            {k === n ? <Check className="h-3.5 w-3.5" /> : k > 0 ? <Minus className="h-3.5 w-3.5" /> : null}
          </span>
          <span className="min-w-0 flex-1 truncate">{d.nom}</span>
          {k > 0 && k < n && <span className="text-xs text-muted">{k}/{n}</span>}
        </button>,
        ...lignesDossiers(d.enfants, profondeur + 1),
      ];
    });

  const titreSection = "mb-1 mt-3 px-1 text-xs font-semibold uppercase tracking-wide text-muted first:mt-0";

  const ajouterTag = (libelle: string) => {
    const l = libelle.trim();
    if (!l) return;
    setTag("");
    faire(appliquer(projets, (p) => assignerTag(p.id, l), (k) => `Tag « ${l} » ajouté à ${lot(k)}.`));
  };

  // En tête quand on vient du bouton « ranger » ; en dernier dans la feuille
  // complète, où la liste des dossiers repousserait tout le reste.
  const blocDossiers = (
    <>
      <p className={titreSection}>Dossiers</p>
      {arbre.length === 0 ? (
        <p className="px-1 py-2 text-sm text-muted">Aucun dossier — créez-en un avec « + Dossier ».</p>
      ) : (
        <div>{lignesDossiers(arbre, 0)}</div>
      )}
    </>
  );

  return (
    <FeuilleBas titre={section === "dossiers" ? `Ranger ${lot(n)}` : `Actions sur ${lot(n)}`} onFermer={onFermer}>
      {section === "dossiers" && blocDossiers}

      {section === "tout" && (
        <>
          <p className={titreSection}>État</p>
          <div className="flex flex-wrap gap-2 px-1">
            {ETATS.map((e) => {
              const k = projets.filter((p) => p.etat === e).length;
              return (
                <button
                  key={e}
                  type="button"
                  disabled={occupe || k === n}
                  onClick={() =>
                    faire(
                      appliquer(projets, (p) => modifier(p.id, { etat: e }), (m) => `${lot(m)} : ${ETAT_LABEL[e].toLowerCase()}.`).then(
                        () => {
                          if (e === "archive") onQuitter();
                        },
                      ),
                      true,
                    )
                  }
                  className="inline-flex items-center gap-1.5 rounded-full border border-bord bg-surface px-3 py-1.5 text-sm active:bg-surface2 disabled:opacity-40"
                >
                  <span className={`h-2 w-2 rounded-full ${ETAT_DOT[e]}`} />
                  {ETAT_LABEL[e]}
                  {k > 0 && k < n && <span className="text-xs text-muted">{k}</span>}
                </button>
              );
            })}
          </div>

          <p className={titreSection}>Tag</p>
          <form
            className="flex items-center gap-2 px-1"
            onSubmit={(e) => {
              e.preventDefault();
              ajouterTag(tag);
            }}
          >
            <label className="flex min-w-0 flex-1 items-center gap-2 rounded-xl border border-bord bg-bg px-3">
              <Tag className="h-4 w-4 shrink-0 text-muted" />
              <input
                value={tag}
                onChange={(e) => setTag(e.target.value)}
                placeholder="Nouveau tag"
                enterKeyHint="done"
                className="min-w-0 flex-1 bg-transparent py-2 text-base outline-none placeholder:text-muted"
              />
            </label>
            <button
              type="submit"
              disabled={occupe || !tag.trim()}
              aria-label="Ajouter le tag"
              className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-indigo-600 text-white disabled:opacity-40"
            >
              <Plus className="h-5 w-5" />
            </button>
          </form>
          {tagsConnus.length > 0 && (
            <div className="mt-2 flex flex-wrap gap-1.5 px-1">
              {tagsConnus.map((t) => {
                const tous = projets.every((p) => p.tags.some((x) => x.libelle === t));
                return (
                  <button
                    key={t}
                    type="button"
                    disabled={occupe || tous}
                    onClick={() => ajouterTag(t)}
                    className="rounded-full bg-surface2 px-2.5 py-1 text-xs active:bg-fg/10 disabled:opacity-40"
                  >
                    + {t}
                  </button>
                );
              })}
            </div>
          )}

          <p className={titreSection}>Connaissance</p>
          <button
            type="button"
            disabled={occupe}
            onClick={() =>
              faire(
                appliquer(
                  projets,
                  (p) => connaissanceApi.ingererProjet(p.id),
                  (k) => `.solo/ relu pour ${lot(k)}.`,
                ),
                true,
              )
            }
            className="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm active:bg-surface2 disabled:opacity-50"
          >
            <RefreshCw className={`h-4 w-4 shrink-0 text-muted ${occupe ? "animate-spin" : ""}`} />
            Synchroniser (relire .solo/ de chaque projet)
          </button>
          {blocDossiers}
        </>
      )}
    </FeuilleBas>
  );
}

import { useCallback, useEffect, useMemo, useState } from "react";
import { Check, ChevronRight, Clock, EyeOff, Plus, RefreshCw, Search, SlidersHorizontal, Trash2, X } from "lucide-react";

import { copieApi, dansLAppMobile } from "../lib/bridge-api";
import { useProjetsStore } from "../stores/projects";
import type { Dossier, ProjetAvecTags } from "../types";
import { ContextMenu } from "../components/ContextMenu";
import { useNotificationsStore } from "../stores/notifications";
import { ETAT_DOT, ETAT_LABEL, couleurIcone, glypheType } from "../features/projects/projet-ui";
import { BoutonTheme } from "./BoutonTheme";
import { adresseProjet, aller } from "./route";
import { BoutonAppMobile } from "./BoutonAppMobile";
import { PastilleCopie } from "./CopieHorsLigne";
import { DesktopContextMenu } from "../features/projects/DesktopContextMenu";
import { ProjectContextMenu } from "../features/projects/ProjectContextMenu";
import { BarreSelection, FeuilleActionsLot } from "./SelectionLot";
import { PresencesProjet } from "../features/projects/PresencesProjet";
import { FilterModal } from "../features/projects/FilterModal";
import { CORBEILLE, filtresVides, nbFiltresStructures, passeFiltres, type Filtres } from "../features/projects/filtres-ui";
import { useCorbeilleStore } from "../stores/corbeille";

/** Ancienneté lisible — même règle que les tuiles du bureau. */
function relatif(iso: string): string {
  const j = Math.floor((Date.now() - new Date(iso).getTime()) / 86_400_000);
  if (j < 1) return "aujourd'hui";
  if (j < 30) return `il y a ${j} j`;
  const m = Math.floor(j / 30);
  if (m < 12) return `il y a ${m} mois`;
  return `il y a ${Math.floor(m / 12)} an(s)`;
}

/** La date qui dit le mieux « quand ai-je touché à ce projet » (calculée par
 *  l'agent : ligne, connaissance ou activité). */
function derniereTrace(p: ProjetAvecTags): string {
  return p.modifie_le || p.derniere_activite_le || p.maj_le;
}

type Filtre = { genre: "tous" } | { genre: "dossier"; id: number } | { genre: "corbeille" };

/** La liste des projets, pensée pour le pouce : une colonne de cartes, les plus
 *  récemment touchés en haut, une recherche, la modale des filtres (type, tag,
 *  activité — la même qu'au bureau) et des pastilles de dossiers. Au bout, les
 *  deux endroits de Solo : « Masqué » et la corbeille, qui ne se voient qu'en
 *  les ouvrant (la règle est dans `passeFiltres`, partagée avec le bureau). */
export function ListeMobile() {
  const { items, dossiers, chargement, erreur, charger, creerDossier, renommerDossier, supprimerDossier } =
    useProjetsStore();
  const notifier = useNotificationsStore((s) => s.notifier);
  const demanderSuppression = useCorbeilleStore((s) => s.demander);
  // Le champ d'un dossier qu'on nomme : `id` nul pour un nouveau.
  const [champDossier, setChampDossier] = useState<{ id: number | null; nom: string } | null>(null);
  const [menuDossier, setMenuDossier] = useState<{ x: number; y: number; dossier: Dossier } | null>(null);
  const [recherche, setRecherche] = useState("");
  const [filtre, setFiltre] = useState<Filtre>({ genre: "tous" });
  // Les critères de la modale (type, tag, activité) ; la recherche reste dans
  // son champ, le dossier dans les pastilles.
  const [criteres, setCriteres] = useState<Filtres>(filtresVides);
  const [modaleFiltres, setModaleFiltres] = useState(false);
  // Les mêmes menus qu'au bureau : « + » ouvre celui de la liste, un appui long
  // sur une carte celui du projet. Ce qui agit sur la machine lui est proposé.
  const [menuListe, setMenuListe] = useState<{ x: number; y: number } | null>(null);
  const [menuProjet, setMenuProjet] = useState<{ x: number; y: number; projet: ProjetAvecTags } | null>(null);
  // Sélection multiple : `null` hors du mode. On y entre par « Sélectionner »
  // dans le menu d'un projet ; ensuite, toucher une carte la coche ou la
  // décoche au lieu de l'ouvrir.
  const [selection, setSelection] = useState<Set<number> | null>(null);
  const [actionsLot, setActionsLot] = useState<"dossiers" | "tout" | null>(null);

  // Le « retour » du téléphone quitte la sélection avant de quitter la liste :
  // entrer dans le mode empile une entrée d'historique (même adresse), que le
  // retour dépile.
  const enSelection = selection !== null;
  useEffect(() => {
    if (!enSelection) return;
    const surRetour = () => {
      setSelection(null);
      setActionsLot(null);
    };
    window.addEventListener("popstate", surRetour);
    return () => window.removeEventListener("popstate", surRetour);
  }, [enSelection]);

  const entrerSelection = useCallback((p: ProjetAvecTags) => {
    history.pushState({ ...(history.state ?? {}), selection: true }, "", window.location.href);
    setSelection(new Set([p.id]));
  }, []);
  const quitterSelection = useCallback(() => {
    setActionsLot(null);
    // Dépiler l'entrée posée en entrant : l'écouteur remet `selection` à null.
    if ((history.state as { selection?: boolean } | null)?.selection) history.back();
    else setSelection(null);
  }, []);
  const basculer = useCallback((p: ProjetAvecTags) => {
    setSelection((s) => {
      if (!s) return s;
      const n = new Set(s);
      if (n.has(p.id)) n.delete(p.id);
      else n.add(p.id);
      return n;
    });
  }, []);

  const visibles = useMemo(() => {
    const q = recherche.trim().toLowerCase();
    const dossier = filtre.genre === "dossier" ? filtre.id : filtre.genre === "corbeille" ? CORBEILLE : null;
    return items
      .filter((p) => passeFiltres(p, { ...criteres, recherche: "" }, dossier, dossiers))
      .filter(
        (p) =>
          q === "" ||
          [p.nom, p.description, p.type, ...p.tags.map((t) => t.libelle)]
            .filter(Boolean)
            .some((x) => String(x).toLowerCase().includes(q)),
      )
      .sort((a, b) => derniereTrace(b).localeCompare(derniereTrace(a)));
  }, [items, dossiers, recherche, filtre, criteres]);

  const lotProjets = useMemo(
    () => (selection ? items.filter((p) => selection.has(p.id)) : []),
    [items, selection],
  );

  // Tous les dossiers, vides compris : un dossier qu'on vient de créer doit
  // se voir, sinon on ne peut ni le renommer ni y ranger un projet.
  // « Masqué » appartient à Solo : il a sa pastille à part, au bout.
  const dossiersUtiles = dossiers.filter((d) => !d.role);
  const masque = dossiers.find((d) => d.role === "masque") ?? null;
  const corbeille = items.filter((p) => p.etat === "archive");
  const enCorbeille = filtre.genre === "corbeille";

  const validerDossier = () => {
    const champ = champDossier;
    setChampDossier(null);
    const nom = champ?.nom.trim();
    if (!champ || !nom) return;
    const fait =
      champ.id === null
        ? creerDossier(nom, null).then((d) => {
            setFiltre({ genre: "dossier", id: d.id });
            notifier(`Dossier « ${nom} » créé — range-y un projet par un appui long sur sa carte.`, "succes");
          })
        : renommerDossier(champ.id, nom);
    void fait.catch((e) => notifier(String(e), "erreur"));
  };
  const nbCriteres = nbFiltresStructures(criteres);

  const pastille = (actif: boolean) =>
    `shrink-0 rounded-full border px-3 py-1.5 text-xs font-medium transition ${
      actif
        ? "border-indigo-600 bg-indigo-600 text-white"
        : "border-bord bg-surface text-fg active:bg-surface2"
    }`;

  return (
    <div className="flex min-h-dvh flex-col bg-bg text-fg">
      {/* En-tête collant : le titre, et tout ce qui trie la liste. */}
      <header className="sticky top-0 z-20 border-b border-bord bg-surface/95 pt-[env(safe-area-inset-top)] backdrop-blur">
        {selection ? (
          <BarreSelection
            projets={lotProjets}
            visibles={visibles}
            onTout={() => setSelection(new Set([...selection, ...visibles.map((p) => p.id)]))}
            onAucun={() => setSelection(new Set())}
            onQuitter={quitterSelection}
            onActions={setActionsLot}
            corbeille={enCorbeille}
          />
        ) : (
        <div className="flex items-center gap-2 px-4 pt-3">
          <div className="min-w-0 flex-1">
            <h1 className="text-lg font-bold">Projets</h1>
            <p className="text-xs text-muted">
              {chargement && items.length === 0
                ? "Chargement…"
                : `${visibles.length} projet${visibles.length > 1 ? "s" : ""}`}
            </p>
          </div>
          <button
            type="button"
            onClick={() => {
              void charger();
              // Dans l'app, actualiser récupère aussi toutes les données d'une
              // traite, pour les avoir hors connexion.
              if (dansLAppMobile()) void copieApi.actualiser().catch(() => undefined);
            }}
            aria-label="Actualiser"
            className="flex h-10 w-10 items-center justify-center rounded-full text-muted active:bg-surface2"
          >
            <RefreshCw className={`h-5 w-5 ${chargement ? "animate-spin" : ""}`} />
          </button>
          <button
            type="button"
            onClick={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              setMenuListe({ x: r.left, y: r.bottom });
            }}
            aria-label="Nouveau projet, scanner, nouveau dossier"
            className="flex h-10 w-10 items-center justify-center rounded-full text-muted active:bg-surface2"
          >
            <Plus className="h-5 w-5" />
          </button>
          <BoutonTheme />
          <BoutonAppMobile />
        </div>
        )}
        {dansLAppMobile() && !selection && (
          <div className="px-4 pt-2">
            <PastilleCopie onActualisee={() => void charger()} />
          </div>
        )}

        <div className="mx-4 mt-3 flex items-center gap-2">
        <label className="flex min-w-0 flex-1 items-center gap-2 rounded-xl border border-bord bg-bg px-3">
          <Search className="h-4 w-4 shrink-0 text-muted" />
          <input
            type="search"
            value={recherche}
            onChange={(e) => setRecherche(e.target.value)}
            placeholder="Nom, type, tag…"
            // 16 px : en dessous, Safari zoome sur le champ à la saisie.
            className="min-w-0 flex-1 bg-transparent py-2.5 text-base outline-none placeholder:text-muted"
          />
          {recherche && (
            <button type="button" onClick={() => setRecherche("")} aria-label="Effacer">
              <X className="h-4 w-4 text-muted" />
            </button>
          )}
        </label>
        <button
          type="button"
          onClick={() => setModaleFiltres(true)}
          aria-label={nbCriteres > 0 ? `Filtres (${nbCriteres} actifs)` : "Filtres"}
          className={`relative flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border ${
            nbCriteres > 0 ? "border-indigo-600 bg-indigo-600 text-white" : "border-bord bg-bg text-muted active:bg-surface2"
          }`}
        >
          <SlidersHorizontal className="h-5 w-5" />
          {nbCriteres > 0 && (
            <span className="absolute -top-1.5 -right-1.5 flex h-5 min-w-5 items-center justify-center rounded-full bg-rose-600 px-1 text-[11px] font-semibold text-white ring-2 ring-surface">
              {nbCriteres}
            </span>
          )}
        </button>
        </div>

        <div className="flex gap-2 overflow-x-auto px-4 py-3 [scrollbar-width:none]">
          <button
            type="button"
            className={pastille(filtre.genre === "tous")}
            onClick={() => setFiltre({ genre: "tous" })}
          >
            Tous
          </button>
          {dossiersUtiles.map((d) => (
            <button
              key={d.id}
              type="button"
              className={pastille(filtre.genre === "dossier" && filtre.id === d.id)}
              onClick={() => setFiltre({ genre: "dossier", id: d.id })}
              // Appui long : renommer, supprimer.
              onContextMenu={(e) => {
                e.preventDefault();
                setMenuDossier({ x: e.clientX, y: e.clientY, dossier: d });
              }}
            >
              {d.nom}
            </button>
          ))}
          {champDossier ? (
            <input
              autoFocus
              value={champDossier.nom}
              onChange={(e) => setChampDossier({ ...champDossier, nom: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter") validerDossier();
                if (e.key === "Escape") setChampDossier(null);
              }}
              onBlur={validerDossier}
              placeholder="Nom du dossier"
              enterKeyHint="done"
              className="w-40 shrink-0 rounded-full border border-indigo-500 bg-surface px-3 py-1.5 text-base outline-none"
            />
          ) : (
            <button
              type="button"
              className={`${pastille(false)} flex items-center gap-1 border-dashed text-muted`}
              onClick={() => setChampDossier({ id: null, nom: "" })}
            >
              <Plus className="h-3.5 w-3.5" /> Dossier
            </button>
          )}
          {masque && (
            <button
              type="button"
              className={`${pastille(filtre.genre === "dossier" && filtre.id === masque.id)} flex items-center gap-1`}
              onClick={() => setFiltre({ genre: "dossier", id: masque.id })}
            >
              <EyeOff className="h-3.5 w-3.5" /> {masque.nom}
            </button>
          )}
          <button
            type="button"
            className={`${pastille(enCorbeille)} flex items-center gap-1`}
            onClick={() => setFiltre({ genre: "corbeille" })}
          >
            <Trash2 className="h-3.5 w-3.5" /> Corbeille{corbeille.length > 0 ? ` · ${corbeille.length}` : ""}
          </button>
        </div>
      </header>

      <main className="flex-1 px-4 pt-3 pb-[calc(1.5rem+env(safe-area-inset-bottom))]">
        {erreur && (
          <p className="mb-3 rounded-xl border border-rose-300 bg-rose-50 p-3 text-sm text-rose-800 dark:border-rose-800 dark:bg-rose-950 dark:text-rose-200">
            L'agent Solo ne répond pas : {erreur}
          </p>
        )}

        {enCorbeille && corbeille.length > 0 && !selection && (
          <div className="mb-3 flex flex-wrap items-center gap-3 rounded-xl border border-bord bg-surface p-3 text-sm">
            <p className="min-w-0 flex-1 text-muted max-md:basis-full">
              Un appui long pour restaurer ou supprimer. Le dossier d'un projet sur le disque n'est jamais
              touché.
            </p>
            <button
              type="button"
              onClick={() => demanderSuppression(corbeille)}
              className="shrink-0 rounded-full border border-rose-500 px-3 py-1.5 text-xs font-semibold text-rose-600 active:bg-rose-500/10 dark:text-rose-400"
            >
              Vider
            </button>
          </div>
        )}
        {masque && filtre.genre === "dossier" && filtre.id === masque.id && visibles.length > 0 && (
          <p className="mb-3 text-xs text-muted">
            Gardés sans être affichés ailleurs. Appui long › « Ne plus masquer » pour en faire réapparaître un.
          </p>
        )}

        {!chargement && visibles.length === 0 && !erreur && (
          <p className="mt-10 text-center text-sm text-muted">
            {recherche || nbCriteres > 0
              ? "Aucun projet ne correspond."
              : enCorbeille
                ? "La corbeille est vide."
                : "Aucun projet ici."}
          </p>
        )}

        {/* `grid-cols-1` explicite (= `minmax(0, 1fr)`) : sans lui, une URL sans
            espace dans une description élargit la colonne au-delà de l'écran. */}
        <ul className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {visibles.map((p) => (
            <li key={p.id}>
              <CarteProjet
                projet={p}
                coche={selection ? selection.has(p.id) : null}
                onBasculer={() => basculer(p)}
                onMenu={(x, y) => setMenuProjet({ x, y, projet: p })}
              />
            </li>
          ))}
        </ul>
      </main>
      {menuDossier && (
        <ContextMenu
          x={menuDossier.x}
          y={menuDossier.y}
          onFermer={() => setMenuDossier(null)}
          items={[
            {
              label: "Renommer",
              onClick: () => setChampDossier({ id: menuDossier.dossier.id, nom: menuDossier.dossier.nom }),
            },
            {
              label: "Supprimer le dossier (les projets restent)",
              danger: true,
              onClick: () => {
                const d = menuDossier.dossier;
                if (filtre.genre === "dossier" && filtre.id === d.id) setFiltre({ genre: "tous" });
                void supprimerDossier(d.id)
                  .then(() => notifier(`Dossier « ${d.nom} » supprimé ; ses projets n'ont pas bougé.`, "succes"))
                  .catch((e) => notifier(String(e), "erreur"));
              },
            },
          ]}
        />
      )}
      {menuListe && <DesktopContextMenu x={menuListe.x} y={menuListe.y} onFermer={() => setMenuListe(null)} />}
      {menuProjet && (
        <ProjectContextMenu
          x={menuProjet.x}
          y={menuProjet.y}
          projet={menuProjet.projet}
          onFermer={() => setMenuProjet(null)}
          onVoir={(proj) => aller(adresseProjet(proj.id))}
          onSelectionner={entrerSelection}
        />
      )}
      {modaleFiltres && (
        <FilterModal filtres={criteres} onChanger={setCriteres} onFermer={() => setModaleFiltres(false)} />
      )}
      {selection && actionsLot && lotProjets.length > 0 && (
        <FeuilleActionsLot
          projets={lotProjets}
          section={actionsLot}
          onFermer={() => setActionsLot(null)}
          onQuitter={quitterSelection}
        />
      )}
    </div>
  );
}

function CarteProjet({
  projet: p,
  coche,
  onBasculer,
  onMenu,
}: {
  projet: ProjetAvecTags;
  /** `null` hors du mode sélection ; sinon, la carte est-elle dans le lot ? */
  coche: boolean | null;
  onBasculer: () => void;
  onMenu: (x: number, y: number) => void;
}) {
  const enSelection = coche !== null;
  return (
    <button
      type="button"
      aria-pressed={enSelection ? coche : undefined}
      onClick={() => (enSelection ? onBasculer() : aller(adresseProjet(p.id)))}
      // Un appui long, sur Android, est un `contextmenu`. En sélection, il
      // coche lui aussi : le menu d'un seul projet n'a plus de sens.
      onContextMenu={(e) => {
        e.preventDefault();
        if (enSelection) onBasculer();
        else onMenu(e.clientX, e.clientY);
      }}
      className={`flex w-full items-start gap-3 rounded-2xl border p-3 text-left shadow-sm transition select-none active:scale-[0.99] ${
        coche
          ? "border-indigo-500 bg-indigo-50 ring-2 ring-indigo-500 dark:bg-indigo-950/40"
          : "border-bord bg-surface active:bg-surface2"
      }`}
    >
      <IconeProjet projet={p} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate font-semibold">{p.nom}</span>
          <span
            className={`h-2 w-2 shrink-0 rounded-full ${ETAT_DOT[p.etat]}`}
            title={ETAT_LABEL[p.etat]}
          />
          <PresencesProjet projet={p} />
        </div>
        {p.description && (
          <p className="mt-0.5 line-clamp-2 text-sm [overflow-wrap:anywhere] text-muted">{p.description}</p>
        )}
        <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted">
          {p.type && <span className="font-medium text-fg/80">{p.type}</span>}
          <span className="inline-flex items-center gap-1">
            <Clock className="h-3 w-3" />
            {relatif(derniereTrace(p))}
          </span>
          {p.tags.slice(0, 3).map((t) => (
            <span key={t.id} className="rounded-full bg-surface2 px-2 py-0.5">
              {t.libelle}
            </span>
          ))}
        </div>
      </div>
      {enSelection ? (
        <span
          aria-hidden
          className={`mt-3 flex h-6 w-6 shrink-0 items-center justify-center rounded-full border-2 ${
            coche ? "border-indigo-600 bg-indigo-600 text-white" : "border-bord"
          }`}
        >
          {coche && <Check className="h-4 w-4" />}
        </span>
      ) : (
        <ChevronRight className="mt-3 h-4 w-4 shrink-0 text-muted" />
      )}
    </button>
  );
}

export function IconeProjet({
  projet: p,
  taille = "md",
}: {
  projet: ProjetAvecTags;
  taille?: "sm" | "md";
}) {
  const dim = taille === "sm" ? "h-8 w-8 rounded-lg text-sm" : "h-12 w-12 rounded-xl text-lg";
  return p.image ? (
    <img src={p.image} alt="" className={`${dim} shrink-0 object-cover`} />
  ) : (
    <span
      className={`${dim} flex shrink-0 items-center justify-center bg-linear-to-br font-bold text-white ${couleurIcone(p.type)}`}
    >
      {glypheType(p.type)}
    </span>
  );
}

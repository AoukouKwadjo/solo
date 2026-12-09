import { useState } from "react";
import {
  Check,
  ChevronDown,
  EyeOff,
  Folder,
  FolderPlus,
  Pencil,
  Plus,
  Trash2,
  X,
} from "lucide-react";

import { useCorbeilleStore } from "../../stores/corbeille";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import type { Dossier } from "../../types";
import {
  aplatirDossiers,
  construireArbreDossiers,
  type NoeudDossier,
} from "./dossiers-ui";
import { CORBEILLE } from "./filtres-ui";

interface Props {
  /** Dossier sélectionné (`null` = « Tout »). */
  actif: number | null;
  onChanger: (id: number | null) => void;
}

/** Barre du bureau : « Tout » + un chip par dossier racine. Un dossier qui a des
 *  sous-dossiers ouvre un **menu déroulant** listant son sous-arbre (sélection +
 *  gestion) ; le « + » crée un dossier racine. Au bout, les deux endroits de
 *  Solo : « Masqué » (un dossier qu'on ne renomme ni ne supprime) et la
 *  corbeille, avec « Vider » quand on y est. */
export function FolderBar({ actif, onChanger }: Props) {
  const dossiers = useProjetsStore((s) => s.dossiers);
  const items = useProjetsStore((s) => s.items);
  const demanderSuppression = useCorbeilleStore((s) => s.demander);
  const racines = construireArbreDossiers(dossiers.filter((d) => !d.role));
  const masque = dossiers.find((d) => d.role === "masque");
  const nbMasques = masque ? items.filter((p) => p.dossier_ids.includes(masque.id) && p.etat !== "archive").length : 0;
  const corbeille = items.filter((p) => p.etat === "archive");
  const pastilleSolo = (estActif: boolean) =>
    `flex items-center gap-1.5 px-3 py-1.5 text-sm font-semibold shadow transition ${
      estActif ? "bg-fg text-bg ring-2 ring-fg/40" : "bg-fg/60 text-bg opacity-70 hover:opacity-100"
    }`;
  const [ouvert, setOuvert] = useState<number | null>(null);
  const [creationRacine, setCreationRacine] = useState(false);

  return (
    <nav className="mx-auto mt-8 flex max-w-4xl flex-wrap items-center justify-center gap-2 px-6">
      <button
        type="button"
        onClick={() => onChanger(null)}
        className={`flex items-center gap-1.5 px-3 py-1.5 text-sm font-semibold shadow transition ${
          actif === null
            ? "scale-105 bg-fg text-bg ring-2 ring-fg/40"
            : "bg-fg/80 text-bg opacity-70 hover:opacity-100"
        }`}
      >
        ✦ Tout
      </button>

      {racines.map((racine) => (
        <FolderChip
          key={racine.id}
          noeud={racine}
          actif={actif}
          ouvert={ouvert === racine.id}
          onOuvrir={() =>
            setOuvert((o) => (o === racine.id ? null : racine.id))
          }
          onFermer={() => setOuvert(null)}
          onChanger={onChanger}
        />
      ))}

      {creationRacine ? (
        <ChampNom
          onValider={(nom) => {
            setCreationRacine(false);
            creer(nom, null);
          }}
          onAnnuler={() => setCreationRacine(false)}
        />
      ) : (
        <button
          type="button"
          onClick={() => setCreationRacine(true)}
          title="Nouveau dossier"
          className="flex items-center gap-1 border border-dashed border-bord px-2.5 py-1.5 text-sm text-muted transition hover:text-fg"
        >
          <Plus className="h-3.5 w-3.5" /> Dossier
        </button>
      )}

      {masque && (
        <button
          type="button"
          onClick={() => onChanger(masque.id)}
          title="Les projets gardés sans être affichés ailleurs"
          className={pastilleSolo(actif === masque.id)}
        >
          <EyeOff className="h-3.5 w-3.5" />
          {masque.nom}
          {nbMasques > 0 && <span className="opacity-70">· {nbMasques}</span>}
        </button>
      )}
      <button
        type="button"
        onClick={() => onChanger(CORBEILLE)}
        title="Les projets mis à la corbeille : les restaurer, ou les supprimer de Solo"
        className={pastilleSolo(actif === CORBEILLE)}
      >
        <Trash2 className="h-3.5 w-3.5" />
        Corbeille
        {corbeille.length > 0 && <span className="opacity-70">· {corbeille.length}</span>}
      </button>
      {actif === CORBEILLE && corbeille.length > 0 && (
        <button
          type="button"
          onClick={() => demanderSuppression(corbeille)}
          className="flex items-center gap-1 border border-rose-500/60 px-2.5 py-1.5 text-sm text-rose-500 transition hover:bg-rose-500/10"
        >
          Vider la corbeille
        </button>
      )}
    </nav>
  );
}

/** Crée un dossier via le store (helper partagé, hors composant pour rester mince). */
function creer(nom: string, parentId: number | null) {
  const { creerDossier } = useProjetsStore.getState();
  const { notifier } = useNotificationsStore.getState();
  if (nom.trim() === "") return;
  void creerDossier(nom.trim(), parentId)
    .then(() => notifier(`Dossier « ${nom.trim()} » créé.`, "succes"))
    .catch((e) => notifier(String(e), "erreur"));
}

interface ChipProps {
  noeud: NoeudDossier;
  actif: number | null;
  ouvert: boolean;
  onOuvrir: () => void;
  onFermer: () => void;
  onChanger: (id: number | null) => void;
}

function FolderChip({
  noeud,
  actif,
  ouvert,
  onOuvrir,
  onFermer,
  onChanger,
}: ChipProps) {
  const estActif = actif != null && sousArbreContient(noeud, actif);
  return (
    <div className="relative">
      <div
        className={`flex items-center shadow transition ${
          estActif
            ? "bg-fg text-bg ring-2 ring-fg/40"
            : "bg-fg/80 text-bg opacity-70 hover:opacity-100"
        }`}
      >
        <button
          type="button"
          onClick={() => onChanger(noeud.id)}
          className="flex items-center gap-1.5 py-1.5 pr-1 pl-3 text-sm font-semibold"
        >
          <Folder className="h-3.5 w-3.5" />
          {noeud.nom}
        </button>
        <button
          type="button"
          onClick={onOuvrir}
          title="Sous-dossiers et gestion"
          className="px-1.5 py-1.5 hover:bg-black/10"
        >
          <ChevronDown
            className={`h-3.5 w-3.5 transition ${ouvert ? "rotate-180" : ""}`}
          />
        </button>
      </div>

      {ouvert && (
        <DossierMenu
          racine={noeud}
          onChanger={(id) => {
            onChanger(id);
            onFermer();
          }}
          onFermer={onFermer}
        />
      )}
    </div>
  );
}

function sousArbreContient(noeud: NoeudDossier, id: number): boolean {
  if (noeud.id === id) return true;
  return noeud.enfants.some((e) => sousArbreContient(e, id));
}

interface MenuProps {
  racine: NoeudDossier;
  onChanger: (id: number) => void;
  onFermer: () => void;
}

/** Menu déroulant d'un dossier : gestion du dossier + arbre de ses sous-dossiers
 *  (chaque ligne sélectionnable, renommable, supprimable ; ajout de sous-dossier). */
function DossierMenu({ racine, onChanger, onFermer }: MenuProps) {
  const renommerDossier = useProjetsStore((s) => s.renommerDossier);
  const supprimerDossier = useProjetsStore((s) => s.supprimerDossier);
  const notifier = useNotificationsStore((s) => s.notifier);
  const [renomme, setRenomme] = useState<number | null>(null);
  const [creationSous, setCreationSous] = useState<number | null>(null);

  const lignes = aplatirDossiers([racine]);

  const supprimer = (d: Dossier) => {
    if (
      !window.confirm(
        `Supprimer le dossier « ${d.nom} » ? Ses sous-dossiers partent avec, les projets reviennent à la racine.`,
      )
    )
      return;
    void supprimerDossier(d.id)
      .then(() => notifier(`Dossier « ${d.nom} » supprimé.`, "succes"))
      .catch((e) => notifier(String(e), "erreur"));
  };

  return (
    <>
      {/* Voile de fermeture au clic extérieur. */}
      <div className="fixed inset-0 z-40" onClick={onFermer} />
      <div className="absolute top-full left-0 z-50 mt-1 max-h-80 w-64 overflow-y-auto border border-bord bg-surface py-1 text-sm text-fg shadow-2xl backdrop-blur-md">
        {lignes.map(({ dossier, profondeur }) => (
          <div key={dossier.id} className="group">
            {renomme === dossier.id ? (
              <div
                className="px-2 py-1"
                style={{ paddingLeft: 8 + profondeur * 14 }}
              >
                <ChampNom
                  initial={dossier.nom}
                  onValider={(nom) => {
                    setRenomme(null);
                    if (nom.trim() && nom.trim() !== dossier.nom)
                      void renommerDossier(dossier.id, nom.trim()).catch((e) =>
                        notifier(String(e), "erreur"),
                      );
                  }}
                  onAnnuler={() => setRenomme(null)}
                />
              </div>
            ) : (
              <div className="flex items-center hover:bg-fg/10">
                <button
                  type="button"
                  onClick={() => onChanger(dossier.id)}
                  className="flex min-w-0 flex-1 items-center gap-1.5 py-1.5 pr-1 text-left"
                  style={{ paddingLeft: 8 + profondeur * 14 }}
                >
                  <Folder className="h-3.5 w-3.5 shrink-0 text-muted" />
                  <span className="truncate">{dossier.nom}</span>
                </button>
                <div className="flex items-center pr-1 opacity-0 transition group-hover:opacity-100">
                  <IconBtn
                    title="Nouveau sous-dossier"
                    onClick={() => setCreationSous(dossier.id)}
                  >
                    <FolderPlus className="h-3.5 w-3.5" />
                  </IconBtn>
                  <IconBtn title="Renommer" onClick={() => setRenomme(dossier.id)}>
                    <Pencil className="h-3.5 w-3.5" />
                  </IconBtn>
                  <IconBtn title="Supprimer" onClick={() => supprimer(dossier)} danger>
                    <Trash2 className="h-3.5 w-3.5" />
                  </IconBtn>
                </div>
              </div>
            )}

            {creationSous === dossier.id && (
              <div
                className="px-2 py-1"
                style={{ paddingLeft: 8 + (profondeur + 1) * 14 }}
              >
                <ChampNom
                  onValider={(nom) => {
                    setCreationSous(null);
                    creer(nom, dossier.id);
                  }}
                  onAnnuler={() => setCreationSous(null)}
                />
              </div>
            )}
          </div>
        ))}
      </div>
    </>
  );
}

function IconBtn({
  children,
  title,
  onClick,
  danger,
}: {
  children: React.ReactNode;
  title: string;
  onClick: () => void;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      title={title}
      onClick={onClick}
      className={`p-1 transition hover:bg-fg/10 ${
        danger ? "text-rose-500" : "text-muted hover:text-fg"
      }`}
    >
      {children}
    </button>
  );
}

/** Petit champ texte inline (création / renommage) — évite `window.prompt`
 *  (peu fiable dans la webview Tauri). Entrée valide, Échap annule. */
function ChampNom({
  initial = "",
  onValider,
  onAnnuler,
}: {
  initial?: string;
  onValider: (nom: string) => void;
  onAnnuler: () => void;
}) {
  const [nom, setNom] = useState(initial);
  return (
    <div className="flex items-center gap-1">
      <input
        autoFocus
        value={nom}
        onChange={(e) => setNom(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") onValider(nom);
          if (e.key === "Escape") onAnnuler();
        }}
        placeholder="Nom du dossier"
        className="w-36 border border-bord bg-surface2 px-2 py-1 text-sm text-fg outline-none focus:border-fg/40"
      />
      <button
        type="button"
        onClick={() => onValider(nom)}
        className="p-1 text-emerald-500 hover:bg-fg/10"
        title="Valider"
      >
        <Check className="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        onClick={onAnnuler}
        className="p-1 text-muted hover:bg-fg/10 hover:text-fg"
        title="Annuler"
      >
        <X className="h-3.5 w-3.5" />
      </button>
    </div>
  );
}

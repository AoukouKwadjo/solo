import { useEffect, useMemo, useState } from "react";
import { Badge, Button, Label, Select, Textarea, TextInput } from "../../components/ui";
import {
  Archive,
  FolderGit2,
  ImagePlus,
  RefreshCw,
  Save,
  Settings,
  Trash2,
  X,
} from "lucide-react";

import { SurfaceCard } from "../../components/SurfaceCard";
import { connaissanceApi, mediaApi } from "../../lib/bridge-api";
import { choisirChemin } from "../../lib/choisir-chemin";
import { useCapacitesStore } from "../../stores/capacites";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";
import type { ElementConnaissance, EtatProjet, ModifProjet } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import { ETAT_LABEL, ETATS, couleurIcone, glypheType } from "../projects/projet-ui";
import { PreferencesSolo } from "../modules/onglets/Memoire";
import { useRevision } from "../../stores/connaissance";
import { BoutonSynchroniser } from "./Synchroniser";

interface Props {
  projetId: number;
}

/** Mappe un libellé d'état issu de la connaissance vers un `EtatProjet`. */
function versEtat(v: string): EtatProjet {
  const s = v.toLowerCase();
  if (/actif|active|en[ _-]?cours/.test(s)) return "actif";
  if (/pause/.test(s)) return "en_pause";
  if (/termin|fini|done|clos/.test(s)) return "termine";
  if (/archiv/.test(s)) return "archive";
  return "candidat";
}

/** Paramètres projet : édition des attributs (réf. design fiche). Reste sur la
 *  page après enregistrement (page à onglet, pas une modale). */
export function ProjectParametres({ projetId }: Props) {
  // Troisième issue de `archi-capacites` : si ni le client ni l'agent ne savent
  // choisir un chemin, le bouton ne doit pas exister plutôt qu'échouer au clic.
  const peutChoisir =
    useCapacitesStore((s) => s.issue("choisir-chemin")) !== "masquer";
  const projet = useProjetsStore((s) => s.items.find((i) => i.id === projetId));
  const modifier = useProjetsStore((s) => s.modifier);
  const charger = useProjetsStore((s) => s.charger);
  const assignerTag = useProjetsStore((s) => s.assignerTag);
  const retirerTag = useProjetsStore((s) => s.retirerTag);
  const notifier = useNotificationsStore((s) => s.notifier);

  const [nom, setNom] = useState(projet?.nom ?? "");
  const [type, setType] = useState(projet?.type ?? "");
  const [description, setDescription] = useState(projet?.description ?? "");
  const [etat, setEtat] = useState<EtatProjet>(projet?.etat ?? "candidat");
  const [nouveauTag, setNouveauTag] = useState("");
  const [enCours, setEnCours] = useState(false);
  const [elements, setElements] = useState<ElementConnaissance[]>([]);

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch(() => setElements([]));
  }, [projetId, revision]);

  // Candidats issus de la connaissance : `fiche` (props/analyse) + dernier sprint.
  const candidats = useMemo(() => {
    const arbre = construireArbre(elements);
    const fiche = arbre.find((n) => n.type_code === "fiche");
    const sprint = arbre
      .filter((n) => n.type_code === "activite")
      .sort((a, b) => (b.cle ?? "").localeCompare(a.cle ?? ""))[0]
      ?.enfants.find((e) => e.type_code === "sprint");

    const str = (v: unknown) => (typeof v === "string" ? v.trim() : "");
    // Le front-matter seulement : l'analyse est un texte long, la comparer à la
    // description d'un projet signalerait un écart à chaque fois.
    const description = str(fiche?.props.description);
    const etatBrut = str(fiche?.props.etat) || str(sprint?.props.statut);
    const cat = fiche?.props.categorie;
    const categories = Array.isArray(cat)
      ? cat.map((c) => String(c).trim()).filter(Boolean)
      : str(cat)
          .split(",")
          .map((c) => c.trim())
          .filter(Boolean);

    return {
      description,
      etat: etatBrut ? versEtat(etatBrut) : null,
      categories,
    };
  }, [elements]);

  if (!projet) {
    return <p className="p-6 text-sm text-muted">Ce projet n'existe plus.</p>;
  }

  const appliquer = async (patch: ModifProjet, message: string) => {
    setEnCours(true);
    try {
      await modifier(projet.id, patch);
      notifier(message, "succes");
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setEnCours(false);
    }
  };

  const enregistrer = () =>
    void appliquer(
      {
        nom: nom.trim(),
        type: type.trim() || null,
        description: description.trim() || null,
        etat,
      },
      "Paramètres enregistrés.",
    );

  // Ce que la fiche dit et que le projet ne dit pas (ou plus). Comparé aux
  // valeurs **enregistrées**, pas au formulaire : une saisie en cours n'est pas
  // un écart, c'est une modification qu'on n'a pas encore faite.
  const ecarts = {
    description:
      candidats.description !== "" && candidats.description !== (projet.description ?? "").trim(),
    etat: candidats.etat != null && candidats.etat !== projet.etat,
    tags: candidats.categories.filter(
      (c) => !projet.tags.some((t) => t.libelle.toLowerCase() === c.toLowerCase()),
    ),
  };
  const nbEcarts =
    (ecarts.description ? 1 : 0) + (ecarts.etat ? 1 : 0) + (ecarts.tags.length > 0 ? 1 : 0);

  // Reprend de la fiche ce qu'on choisit — rien ne se recopie tout seul.
  const reprendre = async (champs: ("description" | "etat" | "tags")[]) => {
    setEnCours(true);
    try {
      const patch: ModifProjet = {};
      if (champs.includes("description") && ecarts.description) {
        patch.description = candidats.description;
        setDescription(candidats.description);
      }
      if (champs.includes("etat") && ecarts.etat && candidats.etat) {
        patch.etat = candidats.etat;
        setEtat(candidats.etat);
      }
      if (Object.keys(patch).length > 0) await modifier(projet.id, patch);
      if (champs.includes("tags")) for (const c of ecarts.tags) await assignerTag(projet.id, c);
      notifier("Repris de la fiche.", "succes");
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setEnCours(false);
    }
  };

  const archiver = () => {
    if (!window.confirm("Mettre ce projet à la corbeille ? Il disparaît des listes ; la corbeille le rend ou le supprime.")) return;
    void appliquer({ etat: "archive" }, "Projet mis à la corbeille.");
  };

  const ajouterTag = async () => {
    const libelle = nouveauTag.trim();
    if (libelle === "") return;
    setNouveauTag("");
    try {
      await assignerTag(projet.id, libelle);
    } catch (e) {
      notifier(String(e), "erreur");
    }
  };

  const choisirIcone = () => {
    choisirChemin({
      titre: "Icône du projet",
      extensions: ["png", "jpg", "jpeg", "gif", "webp", "svg", "ico"],
    })
      .then((chemin) => {
        if (typeof chemin !== "string") return;
        return mediaApi
          .definirIcone(projet.id, chemin)
          .then(() => charger())
          .then(() => notifier("Icône mise à jour.", "succes"));
      })
      .catch((e) => notifier(String(e), "erreur"));
  };

  const retirerIcone = () => {
    mediaApi
      .retirerIcone(projet.id)
      .then(() => charger())
      .then(() => notifier("Icône retirée.", "succes"))
      .catch((e) => notifier(String(e), "erreur"));
  };

  return (
    <div className="h-full overflow-y-auto bg-surface p-6">
      <div className="mx-auto grid sm:grid-cols-2 items-start justify-start gap-6 grid-cols-1">
        <SurfaceCard>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 max-md:basis-full">
              <Settings className="h-5 w-5 text-indigo-500" />
              <div>
                <p className="text-[11px] font-semibold tracking-wide text-muted uppercase">
                  Paramètres
                </p>
                <h2 className="text-lg font-bold text-fg">Attributs du projet</h2>
              </div>
            </div>
            <BoutonSynchroniser
              projetId={projetId}
              portee={["fiche"]}
              titre="Relit .solo/fiche.md, puis montre ce qui diffère des attributs du projet"
            />
          </div>

          {nbEcarts > 0 && (
            <div className="space-y-2 border border-amber-500/40 bg-amber-500/10 p-3 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="font-semibold text-fg max-md:basis-full">
                  La fiche dit autre chose sur {nbEcarts} point{nbEcarts > 1 ? "s" : ""}
                </p>
                <Button
                  color="light"
                  size="xs"
                  onClick={() => void reprendre(["description", "etat", "tags"])}
                  disabled={enCours}
                >
                  <RefreshCw className="mr-1 h-3.5 w-3.5" />
                  Tout reprendre
                </Button>
              </div>
              {ecarts.description && (
                <Ecart
                  libelle="Description"
                  fiche={candidats.description}
                  projet={projet.description || "—"}
                  onReprendre={() => void reprendre(["description"])}
                  disabled={enCours}
                />
              )}
              {ecarts.etat && candidats.etat && (
                <Ecart
                  libelle="État"
                  fiche={ETAT_LABEL[candidats.etat]}
                  projet={ETAT_LABEL[projet.etat]}
                  onReprendre={() => void reprendre(["etat"])}
                  disabled={enCours}
                />
              )}
              {ecarts.tags.length > 0 && (
                <Ecart
                  libelle="Catégories"
                  fiche={ecarts.tags.join(", ")}
                  projet="absentes des tags"
                  onReprendre={() => void reprendre(["tags"])}
                  disabled={enCours}
                />
              )}
            </div>
          )}

          {/* Icône : ajout / modification / retrait (géré ici). */}
          <div>
            <Label className="text-muted">Icône</Label>
            <div className="mt-1 flex items-center gap-3">
              <div className="h-14 w-14 shrink-0 overflow-hidden">
                {projet.image ? (
                  <img
                    src={projet.image}
                    alt={projet.nom}
                    className="h-full w-full object-cover shadow-inner"
                  />
                ) : (
                  <span
                    className={`flex h-full w-full items-center justify-center bg-linear-to-br ${couleurIcone(
                      projet.type,
                    )} text-xl font-semibold text-white shadow-inner`}
                  >
                    {glypheType(projet.type)}
                  </span>
                )}
              </div>
              {peutChoisir && (
                <Button color="light" size="sm" onClick={choisirIcone}>
                  <ImagePlus className="mr-1.5 h-4 w-4" />
                  {projet.image ? "Changer" : "Choisir"}
                </Button>
              )}
              {projet.image && (
                <Button color="red" outline size="sm" onClick={retirerIcone}>
                  <Trash2 className="mr-1.5 h-4 w-4" />
                  Retirer
                </Button>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            <div>
              <Label htmlFor="p-nom" className="text-muted">
                Nom
              </Label>
              <TextInput
                id="p-nom"
                value={nom}
                onChange={(e) => setNom(e.target.value)}
              />
            </div>
            <div>
              <Label htmlFor="p-type" className="text-muted">
                Type / stack
              </Label>
              <TextInput
                id="p-type"
                value={type}
                placeholder="(aucun)"
                onChange={(e) => setType(e.target.value)}
              />
            </div>
          </div>

          <div>
            <Label htmlFor="p-desc" className="text-muted">
              Description
            </Label>
            <Textarea
              id="p-desc"
              rows={3}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
            />
          </div>

          <div>
            <Label htmlFor="p-etat" className="text-muted">
              État
            </Label>
            <Select
              id="p-etat"
              value={etat}
              onChange={(e) => setEtat(e.target.value as EtatProjet)}
            >
              {ETATS.map((v) => (
                <option key={v} value={v}>
                  {ETAT_LABEL[v]}
                </option>
              ))}
            </Select>
          </div>

          <div>
            <Label className="text-muted">Catégories (tags)</Label>
            <div className="mt-1 flex flex-wrap items-center gap-2">
              {projet.tags.map((t) => (
                <Badge key={t.id} color="indigo" className="inline-flex items-center gap-1">
                  {t.libelle}
                  <button
                    type="button"
                    aria-label={`Retirer ${t.libelle}`}
                    onClick={() => void retirerTag(projet.id, t.id)}
                    className="hover:text-fg"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </Badge>
              ))}
              {projet.tags.length === 0 && (
                <span className="text-xs text-muted">Aucune</span>
              )}
            </div>
            <div className="mt-2">
              <TextInput
                placeholder="Ajouter un tag puis Entrée (ex : jeux, web…)"
                value={nouveauTag}
                onChange={(e) => setNouveauTag(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void ajouterTag();
                  }
                }}
              />
            </div>
          </div>

          <div className="flex items-center gap-2 text-xs text-muted">
            <FolderGit2 className="h-3.5 w-3.5 shrink-0" />
            <span className="break-all">{projet.chemin}</span>
          </div>

          <div className="flex items-center justify-between pt-2">
            <Button color="red" outline size="sm" onClick={archiver} disabled={enCours}>
              <Archive className="mr-1.5 h-4 w-4" />
              Mettre à la corbeille
            </Button>
            <Button color="indigo" size="sm" onClick={enregistrer} disabled={enCours}>
              <Save className="mr-1.5 h-4 w-4" />
              {enCours ? "Enregistrement…" : "Enregistrer"}
            </Button>
          </div>
        </SurfaceCard>

        {/* Les réglages de Solo lui-même (thème, budget d'interruptions) :
            venus de l'ancien onglet « Préférences » du module Persona. */}
        <PreferencesSolo />
      </div>
    </div>
  );
}

/** Un écart entre la fiche et un attribut du projet, et le geste qui le résout. */
function Ecart({
  libelle,
  fiche,
  projet,
  onReprendre,
  disabled,
}: {
  libelle: string;
  fiche: string;
  projet: string;
  onReprendre: () => void;
  disabled: boolean;
}) {
  return (
    <div className="flex items-start gap-3">
      <span className="w-20 shrink-0 font-medium text-muted">{libelle}</span>
      <div className="min-w-0 flex-1 space-y-0.5">
        <p className="text-fg">
          <span className="text-muted">Fiche : </span>
          {fiche}
        </p>
        <p className="text-muted">Projet : {projet}</p>
      </div>
      <button
        type="button"
        onClick={onReprendre}
        disabled={disabled}
        className="shrink-0 font-medium text-amber-600 hover:underline disabled:opacity-50"
      >
        Reprendre
      </button>
    </div>
  );
}

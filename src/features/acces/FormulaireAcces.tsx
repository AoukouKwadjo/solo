import { useState } from "react";
import { Lock, Plus, Trash2 } from "lucide-react";

import { Button, Label, Select, TextInput, Textarea } from "../../components/ui";
import { accesApi, MiseEnFile, sceauApi, vaultApi } from "../../lib/bridge-api";
import { surMachine } from "../../lib/mode-client";
import { useNotificationsStore } from "../../stores/notifications";
import { GENRES, type GenreAcces } from "./acces";

const LIBELLE_GENRE: Record<GenreAcces, string> = {
  web: "Site web",
  android: "App Android",
  ios: "App iOS",
  bureau: "App de bureau",
  api: "API",
  bd: "Base de données",
  admin: "Administration",
  ssh: "SSH / serveur",
  stockage: "Stockage",
  autre: "Autre",
};

interface Champ {
  nom: string;
  valeur: string;
}

interface Secret {
  cle: string;
  libelle: string;
  valeur: string;
}

/** Une clé de coffre tirée d'un libellé : « Mot de passe admin » → MOT_DE_PASSE_ADMIN. */
function cleDepuis(texte: string): string {
  return texte
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toUpperCase()
    .replace(/[^A-Z0-9]+/g, "_")
    .replace(/^_|_$/g, "")
    .slice(0, 64);
}

/** Décrire une porte du projet : « TMS est hébergé sur ktl.fasogame.com, avec
 *  tel email admin et tel mot de passe ». Ce qui se lit (adresse, email, nom de
 *  la base, hébergeur) va dans `.solo/acces.md` ; ce qui ne se lit pas va au
 *  coffre — au bureau directement, depuis un appareil **scellé pour la machine**
 *  et proposé avec le reste (Historique › File d'attente). */
export function FormulaireAcces({ projetId, onFin }: { projetId: number; onFin: (cree: boolean) => void }) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const machine = surMachine();
  const [nom, setNom] = useState("");
  const [genre, setGenre] = useState<GenreAcces>("web");
  const [environnement, setEnvironnement] = useState("prod");
  const [adresse, setAdresse] = useState("");
  const [description, setDescription] = useState("");
  const [champs, setChamps] = useState<Champ[]>([{ nom: "email admin", valeur: "" }]);
  const [secrets, setSecrets] = useState<Secret[]>([{ cle: "", libelle: "Mot de passe admin", valeur: "" }]);
  const [enCours, setEnCours] = useState(false);

  const prefixe = cleDepuis(nom);
  const cleDe = (s: Secret) => s.cle.trim() || cleDepuis(`${prefixe} ${s.libelle}`);
  const secretsUtiles = secrets.filter((s) => s.libelle.trim() || s.cle.trim());

  const enregistrer = async () => {
    if (!nom.trim()) return;
    setEnCours(true);
    let proposes = 0;
    const etape = async (faire: () => Promise<unknown>) => {
      try {
        await faire();
      } catch (e) {
        if (e instanceof MiseEnFile) proposes++;
        else throw e;
      }
    };
    try {
      await etape(() =>
        accesApi.ajouter(projetId, {
          nom: nom.trim(),
          genre,
          environnement: environnement.trim() || undefined,
          adresse: adresse.trim() || undefined,
          description: description.trim() || undefined,
          champs: Object.fromEntries(
            champs.filter((c) => c.nom.trim() && c.valeur.trim()).map((c) => [c.nom.trim(), c.valeur.trim()]),
          ),
          secrets: secretsUtiles.map(cleDe),
        }),
      );
      for (const s of secretsUtiles.filter((x) => x.valeur !== "")) {
        const cle = cleDe(s);
        const libelle = s.libelle.trim() || null;
        await etape(() =>
          machine
            ? vaultApi.definir(projetId, cle, s.valeur, libelle)
            : sceauApi.definir(projetId, cle, s.valeur, libelle, { action: `Ranger ${cle} au coffre`, projetId }),
        );
      }
      notifier(
        proposes > 0
          ? `« ${nom.trim()} » : ${proposes} geste(s) proposé(s) à ta machine — les mots de passe y voyagent scellés. Confirme-les dans Historique › File d'attente.`
          : `Accès « ${nom.trim()} » ajouté.`,
        "succes",
      );
      onFin(true);
    } catch (e) {
      notifier(String(e), "erreur");
      setEnCours(false);
    }
  };

  const ligne = "flex flex-wrap items-center gap-2";
  return (
    <section className="space-y-3 border border-indigo-400/50 bg-surface p-4">
      <h3 className="text-sm font-bold text-fg">Nouvel accès</h3>
      <div className="grid gap-3 sm:grid-cols-2">
        <div>
          <Label>Nom</Label>
          <TextInput value={nom} onChange={(e) => setNom(e.target.value)} placeholder="TMS — production" autoFocus />
        </div>
        <div>
          <Label>Genre</Label>
          <Select value={genre} onChange={(e) => setGenre(e.target.value as GenreAcces)}>
            {GENRES.map((g) => (
              <option key={g} value={g}>
                {LIBELLE_GENRE[g]}
              </option>
            ))}
          </Select>
        </div>
        <div>
          <Label>Adresse</Label>
          <TextInput
            value={adresse}
            onChange={(e) => setAdresse(e.target.value)}
            placeholder="https://ktl.fasogame.com · mysql://… · lien de téléchargement"
            inputMode="url"
          />
        </div>
        <div>
          <Label>Environnement</Label>
          <TextInput value={environnement} onChange={(e) => setEnvironnement(e.target.value)} placeholder="prod, test, local…" />
        </div>
      </div>

      <div className="space-y-2">
        <Label>Ce qu'il faut savoir pour entrer (se lit en clair)</Label>
        {champs.map((c, i) => (
          <div key={i} className={ligne}>
            <TextInput
              className="w-40"
              value={c.nom}
              onChange={(e) => setChamps((l) => l.map((x, j) => (j === i ? { ...x, nom: e.target.value } : x)))}
              placeholder="email admin, base, hébergeur…"
            />
            <TextInput
              className="min-w-[10rem] flex-1"
              value={c.valeur}
              onChange={(e) => setChamps((l) => l.map((x, j) => (j === i ? { ...x, valeur: e.target.value } : x)))}
              placeholder="admin@exemple.com · nom_base · Infomaniak"
            />
            <button type="button" aria-label="Retirer" onClick={() => setChamps((l) => l.filter((_, j) => j !== i))}>
              <Trash2 className="h-4 w-4 text-muted" />
            </button>
          </div>
        ))}
        <Button color="light" size="xs" onClick={() => setChamps((l) => [...l, { nom: "", valeur: "" }])}>
          <Plus className="mr-1 h-3.5 w-3.5" />
          Champ
        </Button>
      </div>

      <div className="space-y-2">
        <Label>
          <Lock className="mr-1 inline h-3.5 w-3.5" />
          Secrets (vont au coffre, jamais dans le fichier)
        </Label>
        {secrets.map((s, i) => (
          <div key={i} className={ligne}>
            <TextInput
              className="w-44"
              value={s.libelle}
              onChange={(e) => setSecrets((l) => l.map((x, j) => (j === i ? { ...x, libelle: e.target.value } : x)))}
              placeholder="Mot de passe admin"
            />
            <TextInput
              className="min-w-[10rem] flex-1"
              type="password"
              autoComplete="new-password"
              value={s.valeur}
              onChange={(e) => setSecrets((l) => l.map((x, j) => (j === i ? { ...x, valeur: e.target.value } : x)))}
              placeholder="valeur (vide : à renseigner plus tard)"
            />
            <code className="text-[11px] text-muted">{cleDe(s) || "CLÉ"}</code>
            <button type="button" aria-label="Retirer" onClick={() => setSecrets((l) => l.filter((_, j) => j !== i))}>
              <Trash2 className="h-4 w-4 text-muted" />
            </button>
          </div>
        ))}
        <Button
          color="light"
          size="xs"
          onClick={() => setSecrets((l) => [...l, { cle: "", libelle: "", valeur: "" }])}
        >
          <Plus className="mr-1 h-3.5 w-3.5" />
          Secret
        </Button>
        {!machine && (
          <p className="text-xs text-muted">
            Depuis ce téléphone, chaque valeur est chiffrée pour ta machine avant de partir : ni la file
            d'attente, ni ce téléphone hors connexion ne la gardent lisible.
          </p>
        )}
      </div>

      <div>
        <Label>Notes</Label>
        <Textarea rows={2} value={description} onChange={(e) => setDescription(e.target.value)} />
      </div>

      <div className="flex justify-end gap-2">
        <Button color="light" size="sm" onClick={() => onFin(false)}>
          Annuler
        </Button>
        <Button color="indigo" size="sm" disabled={enCours || !nom.trim()} onClick={() => void enregistrer()}>
          {machine ? "Ajouter" : "Proposer à ma machine"}
        </Button>
      </div>
    </section>
  );
}

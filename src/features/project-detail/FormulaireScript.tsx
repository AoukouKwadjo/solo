import { useState } from "react";
import { ChevronDown, Plus, Trash2 } from "lucide-react";

import { Button, Label, TextInput, Textarea } from "../../components/ui";
import { MiseEnFile, scriptApi, type CommandeNouvelle } from "../../lib/bridge-api";
import { surMachine } from "../../lib/mode-client";
import { useNotificationsStore } from "../../stores/notifications";

const vide = (): CommandeNouvelle => ({ label: "", cmd: "", auto: true });

/** Un nom de fichier tiré de ce qu'on tape : « Déploiement prod » → deploiement-prod. */
function nomDepuis(texte: string): string {
  return texte
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "")
    .slice(0, 64);
}

/** Écrire une séquence de `.solo/script/` depuis Lancement : une neuve, ou des
 *  étapes de plus au bout d'une existante (le reste du fichier ne bouge pas).
 *  Depuis le téléphone, l'écriture est proposée à la machine. */
export function FormulaireScript({
  projetId,
  existants,
  nomInitial = "",
  onFin,
}: {
  projetId: number;
  /** Les séquences du projet (noms de fichier). */
  existants: string[];
  nomInitial?: string;
  onFin: () => void;
}) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const machine = surMachine();
  const [nom, setNom] = useState(nomInitial);
  const [description, setDescription] = useState("");
  const [etapes, setEtapes] = useState<CommandeNouvelle[]>([vide()]);
  const [details, setDetails] = useState<number | null>(null);
  const [enCours, setEnCours] = useState(false);

  const fichier = nomDepuis(nom);
  const existe = existants.includes(fichier);
  const utiles = etapes.filter((e) => e.cmd.trim());
  const changer = (i: number, champ: Partial<CommandeNouvelle>) =>
    setEtapes((l) => l.map((e, j) => (j === i ? { ...e, ...champ } : e)));

  const enregistrer = async () => {
    setEnCours(true);
    try {
      await scriptApi.ajouter(projetId, {
        nom: fichier,
        commandes: utiles,
        description: existe ? undefined : description.trim() || undefined,
      });
      notifier(`Script « ${fichier} » : ${utiles.length} étape(s) ajoutée(s).`, "succes");
      onFin();
    } catch (e) {
      if (e instanceof MiseEnFile) {
        notifier(`Script « ${fichier} » proposé à ta machine : confirme-le dans Historique › File d'attente.`, "succes");
        onFin();
      } else {
        notifier(String(e), "erreur");
        setEnCours(false);
      }
    }
  };

  return (
    <section className="space-y-3 border border-indigo-400/50 bg-surface p-4">
      <div>
        <Label>Séquence</Label>
        <TextInput
          value={nom}
          onChange={(e) => setNom(e.target.value)}
          placeholder="lancement, build, deploiement…"
          list={`scripts-${projetId}`}
          autoFocus={!nomInitial}
        />
        <datalist id={`scripts-${projetId}`}>
          {existants.map((n) => (
            <option key={n} value={n} />
          ))}
        </datalist>
        <p className="mt-1 text-[11px] text-muted">
          {fichier ? (
            <>
              <code>.solo/script/{fichier}.md</code> —{" "}
              {existe ? "existe : les étapes s'ajoutent au bout." : "nouvelle séquence."}
            </>
          ) : (
            "Le nom devient celui du fichier."
          )}
        </p>
      </div>

      <div className="space-y-2">
        <Label>Étapes, dans l'ordre</Label>
        {etapes.map((e, i) => (
          <div key={i} className="space-y-2 border border-bord p-2">
            <div className="flex flex-wrap items-center gap-2">
              <TextInput
                className="w-40"
                value={e.label}
                onChange={(x) => changer(i, { label: x.target.value })}
                placeholder="Libellé"
              />
              <TextInput
                className="min-w-[12rem] flex-1 font-mono"
                value={e.cmd}
                onChange={(x) => changer(i, { cmd: x.target.value })}
                placeholder="npm run dev"
                autoCapitalize="off"
                autoCorrect="off"
                spellCheck={false}
                autoFocus={!!nomInitial && i === 0}
              />
              <label className="flex items-center gap-1 text-xs text-muted" title="Lancée par « Lancer » ; sinon à la demande">
                <input type="checkbox" checked={e.auto} onChange={(x) => changer(i, { auto: x.target.checked })} />
                auto
              </label>
              <button
                type="button"
                aria-label="Options"
                title="Dossier, vérification"
                onClick={() => setDetails(details === i ? null : i)}
              >
                <ChevronDown className={`h-4 w-4 text-muted transition ${details === i ? "rotate-180" : ""}`} />
              </button>
              <button type="button" aria-label="Retirer" onClick={() => setEtapes((l) => l.filter((_, j) => j !== i))}>
                <Trash2 className="h-4 w-4 text-muted" />
              </button>
            </div>
            {details === i && (
              <div className="grid gap-2 sm:grid-cols-3">
                <TextInput
                  value={e.cwd ?? ""}
                  onChange={(x) => changer(i, { cwd: x.target.value })}
                  placeholder="sous-dossier (src-tauri…)"
                />
                <TextInput
                  className="font-mono"
                  value={e.check ?? ""}
                  onChange={(x) => changer(i, { check: x.target.value })}
                  placeholder="vérification : déjà actif ?"
                />
                <TextInput
                  value={e.attendu ?? ""}
                  onChange={(x) => changer(i, { attendu: x.target.value })}
                  placeholder="réponse attendue"
                />
              </div>
            )}
          </div>
        ))}
        <Button color="light" size="xs" onClick={() => setEtapes((l) => [...l, vide()])}>
          <Plus className="mr-1 h-3.5 w-3.5" />
          Étape
        </Button>
      </div>

      {!existe && (
        <div>
          <Label>À quoi sert cette séquence</Label>
          <Textarea rows={2} value={description} onChange={(e) => setDescription(e.target.value)} />
        </div>
      )}

      <div className="flex justify-end gap-2">
        <Button color="light" size="sm" onClick={onFin}>
          Annuler
        </Button>
        <Button color="indigo" size="sm" disabled={enCours || !fichier || utiles.length === 0} onClick={() => void enregistrer()}>
          {machine ? "Ajouter" : "Proposer à ma machine"}
        </Button>
      </div>
    </section>
  );
}

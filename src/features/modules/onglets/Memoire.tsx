import { useEffect, useState } from "react";
import { Check, SkipForward } from "lucide-react";
import {
  Badge,
  Button,
  Label,
  Select,
  Textarea,
  TextInput,
} from "../../../components/ui";
import { ThemeToggle } from "../../../components/ThemeToggle";
import { memoireApi, sollicitationsApi } from "../../../lib/bridge-api";
import type { Sollicitation, ValeurMemoire } from "../../../types";
import { Bloc, Pile } from "./cadre";
import { BoutonSynchroniser } from "../../project-detail/Synchroniser";
import { useRevision } from "../../../stores/connaissance";
import { TuileErreur } from "../../../components/TuileErreur";

// Ce que Solo sait de ce projet, et ce qui lui manque — onglets « Mémoire » et
// « Questions » du module **Projet**.
//
// Ils vivaient dans « Persona », qui désigne désormais les utilisateurs réels du
// produit géré. Rien n'est inventé ici : « Mémoire » est la mémoire du projet
// (S16), « Questions » sont les sollicitations ouvertes (S20). La seule chose
// neuve est le regroupement — un endroit où répondre sans ouvrir une modale.

function grouperParOrigine(valeurs: ValeurMemoire[]): Map<string, ValeurMemoire[]> {
  const par = new Map<string, ValeurMemoire[]>();
  for (const v of valeurs) {
    const origine = v.origine ?? "inconnue";
    const liste = par.get(origine);
    if (liste) liste.push(v);
    else par.set(origine, [v]);
  }
  return par;
}

export function MemoireProjet({ projetId }: { projetId: number }) {
  const [valeurs, setValeurs] = useState<ValeurMemoire[] | null>(null);
  const revision = useRevision(projetId);

  useEffect(() => {
    let vivant = true;
    memoireApi
      .lister(projetId)
      .then((v) => vivant && setValeurs(v))
      .catch(() => vivant && setValeurs([]));
    return () => {
      vivant = false;
    };
  }, [projetId, revision]);

  if (!valeurs) {
    return (
      <Pile>
        <p className="text-xs text-muted">Chargement…</p>
      </Pile>
    );
  }

  const parOrigine = grouperParOrigine(valeurs);

  return (
    <Pile>
      <EnTete
        projetId={projetId}
        titre="Mémoire"
        aide="Ce que Solo a retenu de ce projet : réponses données, produits des recettes."
      />
      <Bloc>
        <h4 className="mb-2 text-sm font-semibold text-fg">Ce qui est acquis</h4>
        {valeurs.length === 0 ? (
          <p className="text-xs text-muted italic">
            Solo ne sait encore rien de ce projet. L&apos;onglet « Questions »
            dit ce qui lui manque.
          </p>
        ) : (
          <p className="text-sm text-fg">
            <strong>{valeurs.length}</strong> valeur
            {valeurs.length > 1 ? "s" : ""}, venue
            {parOrigine.size > 1 ? "s" : ""} de{" "}
            <strong>{parOrigine.size}</strong> origine
            {parOrigine.size > 1 ? "s" : ""}.
          </p>
        )}
      </Bloc>

      {[...parOrigine.entries()].map(([origine, liste]) => (
        <Bloc key={origine}>
          <div className="mb-2 flex items-center gap-2">
            <h4 className="text-sm font-semibold text-fg">{origine}</h4>
            <Badge color="gray" size="sm">
              {liste.length}
            </Badge>
          </div>
          <dl className="space-y-1.5">
            {liste.map((v) => (
              <div key={v.concept} className="flex gap-3 text-xs">
                <dt className="w-44 shrink-0 truncate font-mono text-muted">
                  {v.concept}
                </dt>
                <dd className="min-w-0 flex-1 break-words text-fg">{v.valeur}</dd>
              </div>
            ))}
          </dl>
        </Bloc>
      ))}
    </Pile>
  );
}

export function QuestionsProjet({ projetId }: { projetId: number }) {
  const [demandes, setDemandes] = useState<Sollicitation[] | null>(null);
  const [reponses, setReponses] = useState<Record<number, string>>({});
  const [erreur, setErreur] = useState<string | null>(null);
  const [enCours, setEnCours] = useState(false);
  const revision = useRevision(projetId);

  useEffect(() => {
    let vivant = true;
    sollicitationsApi
      .lister(projetId, "ouverte")
      .then((d) => vivant && setDemandes(d))
      .catch((e) => vivant && setErreur(String(e)));
    return () => {
      vivant = false;
    };
  }, [projetId, revision]);

  const agir = async (action: () => Promise<unknown>) => {
    setEnCours(true);
    setErreur(null);
    try {
      await action();
      setDemandes(await sollicitationsApi.lister(projetId, "ouverte"));
    } catch (e) {
      // Le cœur relit le format et refuse s'il le faut (S52) : son message est
      // plus juste que celui qu'on écrirait ici.
      setErreur(String(e));
    } finally {
      setEnCours(false);
    }
  };

  if (!demandes) {
    return (
      <Pile>
        <p className="text-xs text-muted">Chargement…</p>
      </Pile>
    );
  }

  return (
    <Pile>
      <EnTete
        projetId={projetId}
        titre="Questions"
        aide="Ce qui manque à Solo et qu'aucun calcul ne sait livrer : répondre le range en mémoire."
      />
      {erreur && <TuileErreur erreur={erreur} compacte onFermer={() => setErreur(null)} />}

      {demandes.length === 0 ? (
        <Bloc>
          <p className="text-sm text-muted">
            Rien à demander. Tout ce qui manque a une voie de calcul, ou a déjà
            été refusé — un refus ne se repose pas à l&apos;identique.
          </p>
        </Bloc>
      ) : (
        demandes.map((d) => (
          <Question
            key={d.id}
            demande={d}
            valeur={reponses[d.id] ?? ""}
            onChange={(v) => setReponses((r) => ({ ...r, [d.id]: v }))}
            enCours={enCours}
            onRepondre={() =>
              agir(() => sollicitationsApi.repondre(d.id, reponses[d.id] ?? ""))
            }
            onReporter={() => agir(() => sollicitationsApi.refuser(d.id))}
          />
        ))
      )}
    </Pile>
  );
}

/** Une question, rendue **selon son format déclaré**. Cinq formats, cinq
 *  rendus, **aucune validation** : elle vit dans le cœur depuis S52. */
function Question({
  demande,
  valeur,
  onChange,
  onRepondre,
  onReporter,
  enCours,
}: {
  demande: Sollicitation;
  valeur: string;
  onChange: (v: string) => void;
  onRepondre: () => void;
  onReporter: () => void;
  enCours: boolean;
}) {
  const format = demande.format ?? "texte";
  const options = (demande.options ?? "")
    .split("|")
    .map((o) => o.trim())
    .filter(Boolean);
  const id = `q-${demande.id}`;

  return (
    <Bloc>
      <div className="mb-1 flex items-start gap-2">
        <Label htmlFor={id} className="flex-1 text-sm">
          {demande.libelle}
        </Label>
        <Badge color="gray" size="sm">
          {format}
        </Badge>
      </div>
      <p className="mb-3 font-mono text-[11px] text-muted">{demande.concept}</p>

      {format === "choix" && options.length > 0 ? (
        <Select id={id} value={valeur} onChange={(e) => onChange(e.target.value)}>
          <option value="">— choisir —</option>
          {options.map((o) => (
            <option key={o} value={o}>
              {o}
            </option>
          ))}
        </Select>
      ) : format === "booleen" ? (
        <Select id={id} value={valeur} onChange={(e) => onChange(e.target.value)}>
          <option value="">— répondre —</option>
          <option value="oui">oui</option>
          <option value="non">non</option>
        </Select>
      ) : format === "echelle" ? (
        <div className="flex items-center gap-3">
          <input
            id={id}
            type="range"
            min={0}
            max={10}
            value={valeur === "" ? 5 : Number(valeur)}
            onChange={(e) => onChange(e.target.value)}
            className="flex-1 accent-indigo-500"
          />
          <span className="w-8 text-center text-sm font-semibold tabular-nums text-fg">
            {valeur === "" ? "—" : valeur}
          </span>
        </div>
      ) : format === "fichiers" ? (
        <TextInput
          id={id}
          value={valeur}
          onChange={(e) => onChange(e.target.value)}
          placeholder="nom du fichier déjà confié au projet"
        />
      ) : (
        <Textarea
          id={id}
          rows={2}
          value={valeur}
          onChange={(e) => onChange(e.target.value)}
        />
      )}

      <div className="mt-3 flex items-center gap-2">
        <Button
          size="xs"
          color="indigo"
          disabled={enCours || valeur.trim() === ""}
          onClick={onRepondre}
        >
          <Check className="h-3 w-3" />
          Répondre
        </Button>
        {demande.reportable === 1 && (
          <Button size="xs" color="light" disabled={enCours} onClick={onReporter}>
            <SkipForward className="h-3 w-3" />
            Pas maintenant
          </Button>
        )}
      </div>
    </Bloc>
  );
}

/** Réglages de Solo lui-même, rendus en bas des Paramètres d'un projet. */
export function PreferencesSolo() {
  return (
    <Pile>
      <Bloc>
        <h4 className="mb-2 text-sm font-semibold text-fg">Apparence</h4>
        <div className="flex items-center gap-3">
          <ThemeToggle />
          <span className="text-xs text-muted">
            Clair ou sombre. La couleur des modules ne change pas : elle dit où
            l&apos;on est, pas quel thème est actif.
          </span>
        </div>
      </Bloc>
      <Bloc>
        <h4 className="mb-2 text-sm font-semibold text-fg">Interruptions</h4>
        <p className="text-xs text-muted">
          Six demandes par heure, tous projets confondus. Le tri décide{" "}
          <em>qui</em> passe en premier, le budget décide <em>combien</em>. Ce
          seuil est une constante du binaire : le rendre réglable ferait de
          l&apos;attention une ressource négociable.
        </p>
      </Bloc>
    </Pile>
  );
}

/** L'en-tête des deux onglets : leur nom, et « Synchroniser ». La mémoire et
 *  les questions ne viennent pas de `.solo/`, mais relire le projet leur sert :
 *  toute synchro recharge ces listes (`useRevision`), comme les autres onglets. */
function EnTete({ projetId, titre, aide }: { projetId: number; titre: string; aide: string }) {
  return (
    <Bloc>
      <div className="flex flex-wrap items-center gap-3">
        <div className="min-w-0 flex-1">
          <h3 className="text-sm font-semibold text-fg">{titre}</h3>
          <p className="text-xs text-muted">{aide}</p>
        </div>
        <BoutonSynchroniser
          projetId={projetId}
          portee="projet"
          titre="Relit tout .solo/ du projet, puis recharge cette liste"
        />
      </div>
    </Bloc>
  );
}

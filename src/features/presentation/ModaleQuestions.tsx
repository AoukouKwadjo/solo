import { useEffect, useMemo, useState } from "react";
import { Check, SkipForward } from "lucide-react";
import {
  Badge,
  Button,
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  Label,
  Select,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  TextInput,
  Textarea,
} from "../../components/ui";
import { Markdown } from "../../components/Markdown";
import { sollicitationsApi } from "../../lib/bridge-api";
import type { Sollicitation } from "../../types";
import { TuileErreur } from "../../components/TuileErreur";

// La modale de demandes groupées.
//
// Ce n'est **pas** un constructeur de formulaire. Les trois pièces qu'elle
// assemble existent déjà dans le cœur, et elle n'en réimplémente aucune :
//
//   `sollicitation.regroupable` (S21) → trois manques du même passage font
//                                       **une** demande. C'est un onglet.
//   `budget::repartir` (S40)          → six interruptions par heure, l'unité
//                                       étant le groupe. C'est une ouverture.
//   `sollicitation::FORMATS` (S52)    → cinq formats, chacun vérifié dans le
//                                       cœur à la pose ET à la réponse.
//
// D'où l'absence de Zod et de react-hook-form : la validation existe, elle est
// testée, et deux vérités sur la même règle divergent toujours. Le client rend
// des formats déclarés et laisse le cœur refuser.

interface Props {
  projetId: number;
  ouverte: boolean;
  onFermer: () => void;
}

/** Les demandes regroupées par leur code de regroupement, sinon par concept. */
function grouper(demandes: Sollicitation[]): Map<string, Sollicitation[]> {
  const groupes = new Map<string, Sollicitation[]>();
  for (const d of demandes) {
    const clef = d.groupe ?? d.recette ?? d.concept;
    const existant = groupes.get(clef);
    if (existant) existant.push(d);
    else groupes.set(clef, [d]);
  }
  return groupes;
}

export function ModaleQuestions({ projetId, ouverte, onFermer }: Props) {
  const [demandes, setDemandes] = useState<Sollicitation[]>([]);
  const [reponses, setReponses] = useState<Record<number, string>>({});
  const [enCours, setEnCours] = useState(false);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    if (!ouverte) return;
    sollicitationsApi
      .lister(projetId, "ouverte")
      .then(setDemandes)
      .catch((e) => setErreur(String(e)));
  }, [ouverte, projetId]);

  const groupes = useMemo(() => grouper(demandes), [demandes]);
  const clefs = useMemo(() => [...groupes.keys()], [groupes]);

  const repondre = async (demande: Sollicitation) => {
    const valeur = reponses[demande.id];
    if (valeur === undefined || valeur.trim() === "") return;
    setEnCours(true);
    setErreur(null);
    try {
      // Aucune vérification ici : le cœur relit le format et refuse s'il le
      // faut. Son message est plus juste que celui qu'on écrirait.
      await sollicitationsApi.repondre(demande.id, valeur);
      setDemandes((liste) => liste.filter((d) => d.id !== demande.id));
    } catch (e) {
      setErreur(String(e));
    } finally {
      setEnCours(false);
    }
  };

  const reporter = async (demande: Sollicitation) => {
    setEnCours(true);
    setErreur(null);
    try {
      await sollicitationsApi.refuser(demande.id);
      setDemandes((liste) => liste.filter((d) => d.id !== demande.id));
    } catch (e) {
      // Une demande déclarée non reportable refuse ici, et c'est voulu (S21).
      setErreur(String(e));
    } finally {
      setEnCours(false);
    }
  };

  return (
    <Dialog open={ouverte} onOpenChange={(o) => !o && onFermer()}>
      <DialogContent
        taille="plein"
        titre="Ce que Solo ne sait pas encore"
        description={`${demandes.length} demande${demandes.length > 1 ? "s" : ""} ouverte${demandes.length > 1 ? "s" : ""} · ${clefs.length} groupe${clefs.length > 1 ? "s" : ""}`}
      >
        {demandes.length === 0 ? (
          <DialogBody>
            <p className="text-sm text-muted">
              Rien à demander. Tout ce qui manque a une voie de calcul, ou a déjà
              été refusé — un refus ne se repose pas à l'identique.
            </p>
          </DialogBody>
        ) : (
          <Tabs
            defaultValue={clefs[0]}
            className="flex min-h-0 flex-1 flex-col"
          >
            <div className="shrink-0 px-5 pt-3">
              <TabsList variante="souligne">
                {clefs.map((clef) => (
                  <TabsTrigger key={clef} value={clef} variante="souligne">
                    {clef}
                    <Badge color="gray" size="sm">
                      {groupes.get(clef)?.length ?? 0}
                    </Badge>
                  </TabsTrigger>
                ))}
              </TabsList>
            </div>

            {clefs.map((clef) => (
              <TabsContent
                key={clef}
                value={clef}
                className="min-h-0 flex-1 overflow-y-auto px-5 py-4"
              >
                <div className="space-y-5">
                  {(groupes.get(clef) ?? []).map((demande) => (
                    <Question
                      key={demande.id}
                      demande={demande}
                      valeur={reponses[demande.id] ?? ""}
                      onChange={(v) =>
                        setReponses((r) => ({ ...r, [demande.id]: v }))
                      }
                      onRepondre={() => repondre(demande)}
                      onReporter={() => reporter(demande)}
                      enCours={enCours}
                    />
                  ))}
                </div>
              </TabsContent>
            ))}
          </Tabs>
        )}

        <DialogFooter>
          {erreur && <TuileErreur erreur={erreur} compacte className="mr-auto max-w-lg" />}
          <Button color="light" onClick={onFermer}>
            Fermer
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/**
 * Une question, rendue **selon son format déclaré**.
 *
 * Cinq formats, cinq rendus, aucune validation. Le sixième format n'existe pas :
 * `sollicitation::FORMATS` est fermé parce que chacun suppose une manière de
 * vérifier la réponse (S52).
 */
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

  return (
    <div className="border border-bord bg-surface2 p-4">
      <div className="mb-1 flex items-start gap-2">
        <Label htmlFor={`q-${demande.id}`} className="flex-1 text-sm">
          {demande.libelle}
        </Label>
        <Badge color="gray" size="sm">
          {format}
        </Badge>
        {demande.genre === "proposition" && (
          <Badge color="info" size="sm">proposition</Badge>
        )}
      </div>

      <p className="mb-3 font-mono text-[11px] text-muted">{demande.concept}</p>

      {/* L'explication, quand il y en a une. « Privilégier les explications »
          n'est pas qu'une règle de choix de vue : elle vaut aussi ici. */}
      {demande.proposee && (
        <div className="mb-3 border-l-2 border-indigo-500/40 pl-3">
          <Markdown>{`**Proposé :** ${demande.proposee}`}</Markdown>
        </div>
      )}

      {format === "choix" && options.length > 0 ? (
        <Select
          id={`q-${demande.id}`}
          value={valeur}
          onChange={(e) => onChange(e.target.value)}
        >
          <option value="">— choisir —</option>
          {options.map((o) => (
            <option key={o} value={o}>
              {o}
            </option>
          ))}
        </Select>
      ) : format === "booleen" ? (
        <Select
          id={`q-${demande.id}`}
          value={valeur}
          onChange={(e) => onChange(e.target.value)}
        >
          <option value="">— répondre —</option>
          <option value="oui">oui</option>
          <option value="non">non</option>
        </Select>
      ) : format === "echelle" ? (
        <div className="flex items-center gap-3">
          <input
            id={`q-${demande.id}`}
            type="range"
            min={0}
            max={10}
            step={1}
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
          id={`q-${demande.id}`}
          value={valeur}
          onChange={(e) => onChange(e.target.value)}
          placeholder="nom du fichier déjà confié au projet"
        />
      ) : (
        <Textarea
          id={`q-${demande.id}`}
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
        <Button size="xs" color="light" disabled={enCours} onClick={onReporter}>
          <SkipForward className="h-3 w-3" />
          Pas maintenant
        </Button>
        {format === "fichiers" && (
          <span className="text-[11px] text-muted">
            La réponse <strong>nomme</strong> le fichier, elle ne le transporte
            pas.
          </span>
        )}
      </div>
    </div>
  );
}

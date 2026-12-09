import { useCallback, useEffect, useState } from "react";
import { Badge, Button, Textarea, TextInput } from "../../components/ui";
import { Brain, CheckCircle2, CircleSlash, HelpCircle, RefreshCw } from "lucide-react";

import { SurfaceCard } from "../../components/SurfaceCard";
import { memoireApi, recettesApi, sollicitationsApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import type {
  Instruction,
  PlanRecette,
  Recette,
  Sollicitation,
  ValeurMemoire,
} from "../../types";

interface Props {
  projetId: number;
}

/** Page **Décision** — première fenêtre sur la couche déterministe
 *  (`archi-questions`).
 *
 *  Trois blocs, dans l'ordre où on s'en sert :
 *  1. les **questions ouvertes** — répondre range la réponse en mémoire, où elle
 *     devient un ingrédient présent comme un autre ;
 *  2. les **recettes** et ce qui leur manque — « préparer » transforme le plan
 *     en questions, sans jamais rien exécuter ;
 *  3. la **mémoire** — ce que Solo sait déjà de ce projet.
 *
 *  Aucune décision n'est prise ici : l'écran montre des constats. C'est ce qui
 *  permet de le regarder sans crainte avant que l'exécution n'existe. */
export function DecisionProjet({ projetId }: Props) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [demandes, setDemandes] = useState<Sollicitation[]>([]);
  const [recettes, setRecettes] = useState<Recette[]>([]);
  const [plans, setPlans] = useState<Record<string, PlanRecette>>({});
  const [memoire, setMemoire] = useState<ValeurMemoire[]>([]);
  const [brouillons, setBrouillons] = useState<Record<number, string>>({});
  // L'instruction courante (`archi-prompt`) et la réponse collée en retour.
  const [instruction, setInstruction] = useState<Instruction | null>(null);
  const [retour, setRetour] = useState("");
  // Ce qu'une recette ferait d'irréversible, en attente d'un accord explicite.
  const [aConfirmer, setAConfirmer] = useState<{
    code: string;
    verbes: string[];
  } | null>(null);
  const [enCours, setEnCours] = useState(false);

  const charger = useCallback(async () => {
    const [d, r, m] = await Promise.all([
      sollicitationsApi.lister(projetId, "ouverte"),
      recettesApi.lister(),
      memoireApi.lister(projetId),
    ]);
    setDemandes(d);
    setRecettes(r);
    setMemoire(m);
    // Un plan par recette : c'est le constat, il n'exécute rien.
    const paires = await Promise.all(
      r.map(async (rec) => [rec.code, await recettesApi.plan(projetId, rec.code)] as const),
    );
    setPlans(Object.fromEntries(paires));
  }, [projetId]);

  useEffect(() => {
    charger().catch((e) => notifier(String(e), "erreur"));
  }, [charger, notifier]);

  const agir = (action: () => Promise<unknown>, succes: string) => {
    setEnCours(true);
    action()
      .then(() => charger())
      .then(() => notifier(succes, "succes"))
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setEnCours(false));
  };

  const repondre = (d: Sollicitation) => {
    const reponse = (brouillons[d.id] ?? "").trim();
    if (!reponse) {
      notifier("Une réponse vide ne range rien.", "erreur");
      return;
    }
    agir(
      () => sollicitationsApi.repondre(d.id, JSON.stringify(reponse)),
      `« ${d.concept} » est désormais connu.`,
    );
  };

  // Les demandes d'un même passage regroupable partagent un code : on les
  // présente ensemble, dans l'ordre où elles sont arrivées.
  const groupes = Object.entries(
    demandes.reduce<Record<string, Sollicitation[]>>((acc, d) => {
      const cle = d.groupe ?? `seule-${d.id}`;
      (acc[cle] ??= []).push(d);
      return acc;
    }, {}),
  );

  return (
    <div className="flex flex-col gap-4 p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="flex items-center gap-2 text-base font-semibold text-fg max-md:basis-full">
          <Brain className="h-4 w-4" /> Décision
        </h2>
        <Button size="xs" color="light" disabled={enCours} onClick={() => agir(charger, "À jour.")}>
          <RefreshCw className="mr-1 h-3.5 w-3.5" /> Rafraîchir
        </Button>
      </div>

      {/* 1. Ce qu'on nous demande */}
      <SurfaceCard>
        <h3 className="flex items-center gap-2 text-sm font-semibold text-fg">
          <HelpCircle className="h-4 w-4" /> Questions ouvertes
          <Badge color="gray">{demandes.length}</Badge>
        </h3>
        {demandes.length === 0 ? (
          <p className="text-sm text-fg-muted">
            Rien à demander. Ce qui manque est soit déjà connu, soit livrable
            sans déranger personne.
          </p>
        ) : (
          <ul className="flex flex-col gap-4">
            {groupes.map(([groupe, lot]) => (
              <li key={groupe} className="flex flex-col gap-3">
                {/* Trois manques regroupables ne font qu'**une** demande : on
                    interrompt une fois, pas trois (`archi-champs-sollicitation`). */}
                {lot.length > 1 && (
                  <p className="text-xs text-fg-muted">
                    {lot.length} informations demandées ensemble
                    {lot[0].recette ? ` pour « ${lot[0].recette} »` : ""}
                  </p>
                )}
                {lot.map((d) => (
              <div key={d.id} className="flex flex-col gap-2">
                <div className="flex items-baseline gap-2">
                  <span className="text-sm text-fg">{d.libelle}</span>
                  <Badge color="purple">{d.concept}</Badge>
                  {d.reversible === 1 && <Badge color="green">réversible</Badge>}
                </div>
                <div className="flex gap-2">
                  <TextInput
                    sizing="sm"
                    className="grow"
                    placeholder="Réponse…"
                    value={brouillons[d.id] ?? ""}
                    onChange={(e) =>
                      setBrouillons((b) => ({ ...b, [d.id]: e.target.value }))
                    }
                  />
                  <Button size="xs" disabled={enCours} onClick={() => repondre(d)}>
                    Répondre
                  </Button>
                  {/* « Pas maintenant » n'est pas un échec : la demande est
                      close et conservée, et elle ne revient pas d'elle-même.
                      Le bouton n'existe pas si la voie l'a déclarée non
                      reportable — un drapeau qui ne contraint rien serait
                      décoratif. */}
                  {d.reportable === 1 && (
                    <Button
                      size="xs"
                      color="light"
                      disabled={enCours}
                      onClick={() =>
                        agir(() => sollicitationsApi.refuser(d.id), "Question mise de côté.")
                      }
                    >
                      Pas maintenant
                    </Button>
                  )}
                </div>
              </div>
                ))}
              </li>
            ))}
          </ul>
        )}
      </SurfaceCard>

      {/* 2. Ce que les recettes attendent */}
      <SurfaceCard>
        <h3 className="text-sm font-semibold text-fg">Recettes</h3>
        {recettes.length === 0 ? (
          <p className="text-sm text-fg-muted">
            Aucune recette déclarée. Une recette énumère ce qu'elle exige et ce
            qu'elle produit ; c'est ce qui rend un manque constatable.
          </p>
        ) : (
          <ul className="flex flex-col gap-3">
            {recettes.map((r0) => {
              const r = r0;
              const plan = plans[r.code];
              const manques = plan?.pistes.filter((p) => !p.connu) ?? [];
              return (
                <li key={r.code} className="flex flex-col gap-1">
                  <div className="flex items-center gap-2">
                    {plan?.prete ? (
                      <CheckCircle2 className="h-4 w-4 text-emerald-500" />
                    ) : (
                      <CircleSlash className="h-4 w-4 text-fg-muted" />
                    )}
                    <span className="text-sm font-medium text-fg">
                      {r.libelle ?? r.code}
                    </span>
                    <Badge color="indigo">produit&nbsp;: {r.produit}</Badge>
                    <Button
                      size="xs"
                      color="light"
                      disabled={enCours}
                      onClick={() =>
                        agir(
                          () => recettesApi.preparer(projetId, r.code),
                          "Ce qui manque a été demandé.",
                        )
                      }
                    >
                      Préparer
                    </Button>
                    {/* Dérouler : seulement quand la recette est prête. Le
                        premier clic n'exécute rien si un verbe est
                        irréversible — il rapporte ce qui serait fait. */}
                    {plan?.prete && (
                      <Button
                        size="xs"
                        disabled={enCours}
                        onClick={() =>
                          agir(async () => {
                            const r = await recettesApi.executer(projetId, r0.code);
                            if (r.a_confirmer.length > 0) {
                              setAConfirmer({ code: r0.code, verbes: r.a_confirmer });
                            }
                          }, "Recette déroulée.")
                        }
                      >
                        Dérouler
                      </Button>
                    )}
                    {/* Une impasse n'est pas une fin : on assemble le contexte
                        et on rend la main sous forme d'instruction. */}
                    {(plan?.impasses.length ?? 0) > 0 && (
                      <Button
                        size="xs"
                        color="light"
                        disabled={enCours}
                        onClick={() => {
                          setRetour("");
                          recettesApi
                            .instruction(projetId, r.code)
                            .then(setInstruction)
                            .catch((e) => notifier(String(e), "erreur"));
                        }}
                      >
                        Instruction
                      </Button>
                    )}
                  </div>
                  {plan?.tronque && (
                    <p className="ml-6 text-xs text-amber-500">
                      composition tronquée (profondeur ou cycle) — le plan
                      affiché est incomplet
                    </p>
                  )}
                  {manques.length > 0 && (
                    <ul className="ml-6 flex flex-col gap-0.5 text-xs text-fg-muted">
                      {manques.map((p) => (
                        <li key={p.concept}>
                          {p.concept} —{" "}
                          {p.voies.length === 0 ? (
                            <span className="text-amber-500">
                              impasse : aucune voie déclarée
                            </span>
                          ) : (
                            p.voies
                              .map(
                                (v) =>
                                  `${v.genre} (machine ${v.cout_machine} · attention ${v.cout_attention})`,
                              )
                              .join(" · ")
                          )}
                          {/* Composition : ce qu'il faudrait pour la recette
                              qui produirait cet ingrédient. */}
                          {p.sous_plan && (
                            <span className="text-fg-muted">
                              {" "}
                              → « {p.sous_plan.recette} » attend{" "}
                              {p.sous_plan.pistes
                                .filter((s) => !s.connu)
                                .map((s) => s.concept)
                                .join(", ") || "rien"}
                            </span>
                          )}
                        </li>
                      ))}
                    </ul>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </SurfaceCard>

      {/* 2 bis. Ce qui ne se défait pas se confirme (security.md §6) */}
      {aConfirmer && (
        <SurfaceCard>
          <h3 className="text-sm font-semibold text-fg">
            Confirmer — {aConfirmer.code}
          </h3>
          <p className="text-sm text-fg-muted">
            Cette recette contient {aConfirmer.verbes.length} action(s) qui ne se
            défont pas : <strong>{aConfirmer.verbes.join(", ")}</strong>. Rien
            n'a été fait.
          </p>
          <div className="flex gap-2">
            <Button
              size="xs"
              disabled={enCours}
              onClick={() =>
                agir(async () => {
                  await recettesApi.executer(projetId, aConfirmer.code, true);
                  setAConfirmer(null);
                }, "Recette déroulée.")
              }
            >
              Confirmer et dérouler
            </Button>
            <Button size="xs" color="light" onClick={() => setAConfirmer(null)}>
              Annuler
            </Button>
          </div>
        </SurfaceCard>
      )}

      {/* 2 ter. L'impasse, rendue utile */}
      {instruction && (
        <SurfaceCard>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-semibold text-fg max-md:basis-full">
              Instruction — {instruction.recette}
            </h3>
            <Button size="xs" color="light" onClick={() => setInstruction(null)}>
              Fermer
            </Button>
          </div>
          <p className="text-xs text-fg-muted">
            Solo assemble ce qu'il sait et déclare le format attendu ; il ne
            rédige pas. Copie ce texte dans un outil qui sait répondre, puis
            colle le retour ci-dessous.
          </p>
          <pre className="max-h-64 overflow-auto whitespace-pre-wrap rounded border border-bord bg-surface p-3 text-xs text-fg">
            {instruction.texte}
          </pre>
          <Textarea
            rows={4}
            placeholder="concept = valeur"
            value={retour}
            onChange={(e) => setRetour(e.target.value)}
          />
          <Button
            size="xs"
            disabled={enCours || retour.trim() === ""}
            onClick={() =>
              agir(async () => {
                const r = await recettesApi.rangerReponse(
                  projetId,
                  instruction.recette,
                  retour,
                );
                setRetour("");
                if (r.ignorees.length > 0) {
                  notifier(
                    `${r.ignorees.length} ligne(s) non rangée(s) — voir les anomalies.`,
                    "erreur",
                  );
                }
              }, "Réponse rangée.")
            }
          >
            Ranger la réponse
          </Button>
        </SurfaceCard>
      )}

      {/* 3. Ce qu'on sait déjà */}
      <SurfaceCard>
        <h3 className="text-sm font-semibold text-fg">
          Mémoire <Badge color="gray">{memoire.length}</Badge>
        </h3>
        {memoire.length === 0 ? (
          <p className="text-sm text-fg-muted">
            Rien de connu pour ce projet. Chaque réponse rangée ici évite de
            repayer la même information.
          </p>
        ) : (
          <ul className="flex flex-col gap-1 text-sm">
            {memoire.map((v) => (
              <li key={v.id} className="flex items-baseline gap-2">
                <Badge color="purple">{v.concept}</Badge>
                <span className="grow truncate text-fg">{v.valeur}</span>
                <span className="text-xs text-fg-muted">{v.origine}</span>
              </li>
            ))}
          </ul>
        )}
      </SurfaceCard>
    </div>
  );
}

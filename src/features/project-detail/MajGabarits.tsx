import { useEffect, useState, type ReactNode } from "react";
import { FilePlus2, FileSymlink, RefreshCcwDot } from "lucide-react";

import {
  Badge,
  Button,
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
} from "../../components/ui";
import { connaissanceApi } from "../../lib/bridge-api";
import { surMachine } from "../../lib/mode-client";
import { useGabaritsStore } from "../../stores/gabarits";
import { useNotificationsStore } from "../../stores/notifications";
import type { FichierGabarit } from "../../types";

/** Où l'agent laisse sa note à Claude (cf. `NOTE_MISE_A_JOUR` dans le cœur). */
const NOTE = ".claude/rules/solo-mise-a-jour.md";

/** Le bouton de la Fiche : ouvre l'aperçu, ne remplace rien par lui-même. */
export function BoutonMajGabarits({ projetId, nom }: { projetId: number; nom: string }) {
  const ouvrir = useGabaritsStore((s) => s.ouvrir);
  return (
    <Button
      color="light"
      size="sm"
      onClick={() => ouvrir({ id: projetId, nom })}
      title="Remplacer les commandes et règles de .claude/ par la version actuelle de Solo"
    >
      <RefreshCcwDot className="mr-1.5 h-4 w-4" />
      Gabarits .claude
    </Button>
  );
}

/** La modale de mise à jour des gabarits, montée une seule fois (bureau).
 *
 *  Deux temps : l'aperçu (rien n'est écrit), puis la confirmation. Remplacer
 *  un fichier efface ce que le projet y avait changé — ça se voit avant. */
export function ModaleMajGabarits() {
  const projet = useGabaritsStore((s) => s.projet);
  const fermer = useGabaritsStore((s) => s.fermer);
  const notifier = useNotificationsStore((s) => s.notifier);
  const [plan, setPlan] = useState<FichierGabarit[] | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const [enCours, setEnCours] = useState(false);
  // L'aperçu lit le disque : depuis un appareil, la mise à jour est proposée à
  // la machine, qui montrera la commande avant de l'exécuter.
  const machine = surMachine();

  useEffect(() => {
    setPlan(null);
    setErreur(null);
    if (!projet || !machine) return;
    let vivant = true;
    connaissanceApi
      .comparerGabarits(projet.id)
      .then((p) => vivant && setPlan(p))
      .catch((e) => vivant && setErreur(String(e)));
    return () => {
      vivant = false;
    };
  }, [projet, machine]);

  const remplaces = plan?.filter((f) => f.etat === "remplace") ?? [];
  const ajoutes = plan?.filter((f) => f.etat === "ajoute") ?? [];
  const aJour = plan?.filter((f) => f.etat === "identique") ?? [];
  const n = remplaces.length + ajoutes.length;

  const appliquer = () => {
    if (!projet) return;
    setEnCours(true);
    if (!machine) {
      connaissanceApi
        .mettreAJourGabarits(projet.id, { action: "Mettre à jour les gabarits .claude", projetId: projet.id })
        .then(() => fermer())
        // « Proposé à ta machine » : un message passager, et la modale se ferme.
        .catch((e) => {
          notifier(String(e), "erreur");
          fermer();
        })
        .finally(() => setEnCours(false));
      return;
    }
    connaissanceApi
      .mettreAJourGabarits(projet.id)
      .then(() => {
        notifier(
          `Gabarits de « ${projet.nom} » à jour : ${n} fichier${n > 1 ? "s" : ""} écrit${n > 1 ? "s" : ""}, Claude prévenu.`,
          "succes",
        );
        fermer();
      })
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setEnCours(false));
  };

  return (
    <Dialog open={projet != null} onOpenChange={(o) => !o && fermer()}>
      {projet && (
        <DialogContent
          taille="md"
          titre={`Mettre à jour les gabarits — ${projet.nom}`}
          description="Les commandes, règles et contrat que Solo a déposés dans .claude/, remplacés par leur version actuelle."
        >
          <DialogBody className="space-y-4 text-sm">
            {!machine && (
              <p className="text-muted">
                Ta machine comparera les gabarits et remplacera ceux qui ont changé, une fois que tu auras
                confirmé la mise à jour devant elle (Historique › File d'attente). Ni <code>.solo/</code>, ni les
                fichiers propres au projet ne sont touchés.
              </p>
            )}
            {erreur && <p className="text-red-600 dark:text-red-400">{erreur}</p>}
            {machine && !erreur && !plan && <p className="text-muted">Comparaison avec les gabarits…</p>}

            {plan && (
              <>
                <div className="flex flex-wrap gap-2">
                  <Badge color="warning">{remplaces.length} à remplacer</Badge>
                  <Badge color="green">{ajoutes.length} à ajouter</Badge>
                  <Badge color="gray">{aJour.length} déjà à jour</Badge>
                </div>

                {n === 0 ? (
                  <p className="text-muted">
                    Tout est déjà à jour : ce projet a les gabarits actuels de Solo.
                  </p>
                ) : (
                  <>
                    <ListeFichiers
                      titre="Remplacés"
                      icone={<FileSymlink className="h-4 w-4 text-amber-500" />}
                      aide="Ce que le projet y avait changé sera perdu (git le garde, s'il suit .claude/)."
                      fichiers={remplaces}
                    />
                    <ListeFichiers
                      titre="Ajoutés"
                      icone={<FilePlus2 className="h-4 w-4 text-emerald-500" />}
                      fichiers={ajoutes}
                    />
                    <div className="rounded-md border border-indigo-500/30 bg-indigo-500/5 px-3 py-2 text-xs text-fg">
                      Claude en sera prévenu par <code>{NOTE}</code>, qu'il lit à chaque
                      session : ce sont des mises à jour de Solo, pas un travail sur le
                      projet.
                    </div>
                  </>
                )}

                <p className="text-xs text-muted">
                  Jamais touchés : <code>.solo/</code> (la connaissance du projet) et les
                  fichiers de <code>.claude/</code> qui ne viennent pas de Solo.
                </p>
              </>
            )}
          </DialogBody>
          <DialogFooter>
            <Button color="light" size="sm" onClick={fermer}>
              Annuler
            </Button>
            <Button
              color="indigo"
              size="sm"
              onClick={appliquer}
              disabled={enCours || (machine && n === 0)}
            >
              {!machine
                ? "Proposer à ma machine"
                : enCours
                ? "Mise à jour…"
                : n === 0
                  ? "Rien à mettre à jour"
                  : `Mettre à jour ${n} fichier${n > 1 ? "s" : ""}`}
            </Button>
          </DialogFooter>
        </DialogContent>
      )}
    </Dialog>
  );
}

function ListeFichiers({
  titre,
  icone,
  aide,
  fichiers,
}: {
  titre: string;
  icone: ReactNode;
  aide?: string;
  fichiers: FichierGabarit[];
}) {
  if (fichiers.length === 0) return null;
  return (
    <section>
      <h3 className="flex items-center gap-1.5 text-xs font-semibold tracking-wide text-muted uppercase">
        {icone}
        {titre}
      </h3>
      {aide && <p className="mt-0.5 text-xs text-muted">{aide}</p>}
      <ul className="mt-1.5 space-y-0.5 font-mono text-xs">
        {fichiers.map((f) => (
          <li key={f.chemin} className="truncate">
            .claude/{f.chemin}
          </li>
        ))}
      </ul>
    </section>
  );
}

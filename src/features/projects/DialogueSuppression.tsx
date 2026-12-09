import { useState } from "react";
import { Trash2 } from "lucide-react";

import { Button, Dialog, DialogBody, DialogContent, DialogFooter } from "../../components/ui";
import { MiseEnFile } from "../../lib/bridge-api";
import { useCorbeilleStore } from "../../stores/corbeille";
import { useNotificationsStore } from "../../stores/notifications";
import { useProjetsStore } from "../../stores/projects";

/** La confirmation d'une suppression **définitive** (`security.md` §6) : ce qui
 *  part (la ligne du projet, sa connaissance en base), ce qui reste (son dossier
 *  sur le disque, jamais touché), et que c'est sans retour. Depuis un appareil,
 *  la suppression est proposée à la machine, qui la confirme à son tour. */
export function DialogueSuppression() {
  const projets = useCorbeilleStore((s) => s.aSupprimer);
  const fermer = useCorbeilleStore((s) => s.fermer);
  const supprimer = useProjetsStore((s) => s.supprimer);
  const notifier = useNotificationsStore((s) => s.notifier);
  const [enCours, setEnCours] = useState(false);

  if (!projets) return null;
  const n = projets.length;
  const lot = `${n} projet${n > 1 ? "s" : ""}`;

  const confirmer = async () => {
    setEnCours(true);
    let faits = 0;
    let proposes = 0;
    let erreur: unknown = null;
    // Un à un : chaque suppression recharge la liste.
    for (const p of projets) {
      try {
        await supprimer(p.id, p.nom);
        faits += 1;
      } catch (e) {
        if (e instanceof MiseEnFile) proposes += 1;
        else erreur = e;
      }
    }
    setEnCours(false);
    fermer();
    if (proposes > 0)
      notifier(
        `${proposes === n ? lot : `${proposes} sur ${n}`} proposé${proposes > 1 ? "s" : ""} à ta machine : la suppression attend ta confirmation devant elle.`,
        "info",
      );
    if (faits > 0) notifier(`${faits} projet${faits > 1 ? "s" : ""} supprimé${faits > 1 ? "s" : ""} de Solo.`, "succes");
    if (erreur !== null) notifier(String(erreur), "erreur");
  };

  return (
    <Dialog open onOpenChange={(o) => !o && !enCours && fermer()}>
      <DialogContent taille="sm" titre={`Supprimer définitivement ${lot} ?`} fermable={!enCours}>
        <DialogBody className="space-y-3 text-sm text-fg">
          <ul className="space-y-0.5 rounded-xl bg-surface2 p-3 text-xs">
            {projets.slice(0, 5).map((p) => (
              <li key={p.id} className="truncate font-medium">
                {p.nom}
              </li>
            ))}
            {n > 5 && <li className="text-muted">et {n - 5} autre{n - 5 > 1 ? "s" : ""}</li>}
          </ul>
          <p>
            {n > 1 ? "Ils disparaissent" : "Il disparaît"} de Solo, avec tout ce que Solo en sait : fiche,
            notes, idéations, accès, historique.
          </p>
          <p className="text-muted">
            {n > 1
              ? "Leurs dossiers sur le disque ne sont pas touchés : le code et le .solo/ restent, et un scan les retrouverait."
              : "Son dossier sur le disque n'est pas touché : le code et le .solo/ restent, et un scan le retrouverait."}
          </p>
          <p className="font-medium text-rose-600 dark:text-rose-400">C'est sans retour.</p>
        </DialogBody>
        <DialogFooter>
          <Button color="light" size="sm" disabled={enCours} onClick={fermer}>
            Annuler
          </Button>
          <Button color="red" size="sm" disabled={enCours} onClick={() => void confirmer()}>
            <Trash2 className="mr-1.5 h-4 w-4" />
            Supprimer définitivement
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

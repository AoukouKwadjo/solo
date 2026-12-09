import { connaissanceApi, MiseEnFile, runnerApi, terminalApi } from "../../lib/bridge-api";
import { useTerminalStore } from "../../stores/terminal";

type Notifier = (
  message: string,
  type?: "info" | "succes" | "erreur",
) => void;

/** Lance un projet : exécute les commandes `auto` de son bloc `lancement`
 *  (séquence terminal), dans l'ordre, via le runner. Faute de séquence, ouvre
 *  le dossier.
 *
 *  Depuis un téléphone, chaque commande est un geste **proposé** à la machine
 *  (Historique › File d'attente) : on les propose toutes, puis on le dit. */
export async function lancerProjet(
  projet: { id: number; nom: string; chemin: string },
  notifier: Notifier,
): Promise<void> {
  try {
    const elements = await connaissanceApi.lister(projet.id);
    // Bloc de lancement : `script/lancement.md` (type `script-lancement`) ;
    // repli sur l'ancien type `lancement` pour ne rien casser.
    const lancement =
      elements.find((e) => e.type_code === "script-lancement") ??
      elements.find((e) => e.type_code === "lancement");

    if (!lancement) {
      await runnerApi.ouvrirChemin(projet.chemin, {
        action: `Ouvrir le dossier de « ${projet.nom} »`,
        projetId: projet.id,
      });
      notifier(`« ${projet.nom} » : pas de séquence — dossier ouvert.`, "info");
      return;
    }

    const v = JSON.parse(lancement.valeur) as {
      props?: { commandes?: unknown[] };
    };
    const commandes = Array.isArray(v.props?.commandes)
      ? (v.props.commandes as Record<string, unknown>[])
      : [];
    const autos = commandes
      .filter((c) => c.auto === true)
      .sort((a, b) => Number(a.ordre ?? 0) - Number(b.ordre ?? 0));

    if (autos.length === 0) {
      notifier("Aucune commande auto à lancer.", "info");
      return;
    }

    // Une session de terminal par commande : la sortie se suit dans l'onglet
    // Lancement › Exécution, au lieu de partir dans un processus muet.
    let proposees = 0;
    for (const c of autos) {
      const cmd = String(c.cmd ?? "");
      if (cmd === "") continue;
      const titre = String(c.label ?? c.code ?? cmd);
      try {
        const id = await terminalApi.demarrer(titre, cmd, projet.chemin, {
          action: `Lancer « ${projet.nom} » — ${titre}`,
          projetId: projet.id,
        });
        useTerminalStore.getState().choisir(projet.id, id);
      } catch (e) {
        if (!(e instanceof MiseEnFile)) throw e;
        proposees += 1;
      }
    }
    if (proposees > 0) {
      notifier(
        `Lancement de « ${projet.nom} » envoyé à ta machine (${proposees} commande(s)) : à confirmer là-bas, dans Historique › File d'attente.`,
        "info",
      );
      return;
    }
    notifier(
      `Lancement de « ${projet.nom} » (${autos.length} commande(s)).`,
      "succes",
    );
  } catch (e) {
    notifier(String(e), "erreur");
  }
}

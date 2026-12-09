import { useCallback, useEffect, useState } from "react";
import { ArrowUp, RefreshCw, Smartphone } from "lucide-react";

import {
  Button,
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
} from "../components/ui";
import {
  appMobileApi,
  dansLAppMobile,
  type ProgressionMaj,
  type VersionAppMobile,
} from "../lib/bridge-api";

const CLASSE =
  "relative flex h-10 w-10 items-center justify-center rounded-full";

/** Toutes les dix minutes, et chaque fois qu'on revient sur l'app : une
 *  construction déposée pendant qu'elle dormait se voit au réveil. */
const INTERVALLE = 10 * 60_000;

/** La dernière construction servie par l'agent. `lu` : au moins une réponse
 *  (une absence d'APK se distingue alors d'une question encore en route) ;
 *  `relire` : la vérification à la demande, qui rend la version lue. */
function useVersion() {
  const [version, setVersion] = useState<VersionAppMobile | null>(null);
  const [lu, setLu] = useState(false);
  const relire = useCallback(
    () =>
      appMobileApi.version().then((v) => {
        setVersion(v);
        setLu(true);
        return v;
      }),
    [],
  );
  useEffect(() => {
    const lire = () => relire().catch(() => undefined);
    void lire();
    const t = window.setInterval(lire, INTERVALLE);
    const visible = () => {
      if (document.visibilityState === "visible") void lire();
    };
    document.addEventListener("visibilitychange", visible);
    return () => {
      window.clearInterval(t);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [relire]);
  return { version, lu, relire };
}

const date = (ms: number) =>
  new Date(ms).toLocaleString("fr-FR", { dateStyle: "medium", timeStyle: "short" });

/** Une construction plus récente que celle-ci ? Sans identité (APK d'avant ce
 *  bouton), on ne sait pas, et on ne prétend pas qu'une mise à jour existe. */
const plusRecente = (v: VersionAppMobile | null) =>
  v !== null && v.construction !== null && v.construction > __CONSTRUCTION__;

const mo = (octets: number) => `${(octets / 1_048_576).toFixed(0)} Mo`;

/** Les temps d'une mise à jour faite dans l'app. `a-jour` : rien de plus
 *  récent sur la machine, la fenêtre dit quelle version tourne et propose de
 *  revérifier. */
type Phase =
  | { etat: "a-jour"; verification: "repos" | "en-cours" | "echec" }
  | { etat: "confirmer" }
  | { etat: "telechargement"; progression: ProgressionMaj | null }
  | { etat: "autorisation" }
  | { etat: "installation" }
  | { etat: "erreur"; message: string };

/** L'app du téléphone, dans la barre du haut.
 *
 *  - **dans le navigateur** : « Installer l'app » — télécharge l'APK servi par
 *    l'agent ;
 *  - **dans l'app** : toujours la flèche de mise à jour. Une construction plus
 *    récente servie par l'agent ajoute une pastille rouge sur le bord
 *    haut-droit du bouton. Un appui ouvre la fenêtre de version : à jour, elle
 *    dit quelle version tourne et propose de vérifier à nouveau ; sinon, elle
 *    demande de confirmer. **Rien ne s'applique tout seul** : l'APK se
 *    télécharge **dans l'app** (jamais par le navigateur), et l'installateur
 *    d'Android demande encore son accord.
 *
 *  Dans un navigateur, sans APK construit sur la machine, le bouton
 *  n'apparaît pas.
 *  `seulementMiseAJour` : ne rien montrer tant qu'il n'y a rien à faire (la
 *  barre d'un projet n'a pas la place d'une icône inerte). `clair` : sur un
 *  fond coloré. */
export function BoutonAppMobile({
  seulementMiseAJour = false,
  clair = false,
}: {
  seulementMiseAJour?: boolean;
  clair?: boolean;
}) {
  const { version, lu, relire } = useVersion();
  const [ouvert, setOuvert] = useState(false);
  const [phase, setPhase] = useState<Phase>({ etat: "confirmer" });
  const natif = dansLAppMobile();

  const miseAJour = natif && plusRecente(version);
  const teinte = clair
    ? "text-white active:bg-white/15"
    : "text-muted active:bg-surface2";

  if (!natif) {
    if (!version || seulementMiseAJour) return null;
    // Dans un navigateur, la page télécharge l'APK elle-même.
    const titre = `Installer l'app Android (${mo(version.taille)})`;
    return (
      <button
        type="button"
        onClick={() => void appMobileApi.adresse(version.chemin).then(appMobileApi.telecharger)}
        title={titre}
        aria-label={titre}
        className={`${CLASSE} ${teinte}`}
      >
        <Smartphone className="h-5 w-5" />
      </button>
    );
  }
  if (seulementMiseAJour && !miseAJour) return null;

  const verifier = async () => {
    setPhase({ etat: "a-jour", verification: "en-cours" });
    try {
      const v = await relire();
      setPhase(plusRecente(v) ? { etat: "confirmer" } : { etat: "a-jour", verification: "repos" });
    } catch {
      setPhase({ etat: "a-jour", verification: "echec" });
    }
  };

  const construite = version?.construction ? date(version.construction) : null;

  // Tout se passe dans l'app : téléchargement, puis l'installateur d'Android.
  const mettreAJour = async () => {
    if (!version) return;
    setPhase({ etat: "telechargement", progression: null });
    try {
      const r = await appMobileApi.installer(version.chemin, (progression) =>
        setPhase({ etat: "telechargement", progression }),
      );
      setPhase({
        etat: r === "autorisation" ? "autorisation" : "installation",
      });
    } catch (e) {
      setPhase({ etat: "erreur", message: String(e) });
    }
  };
  const reessayerInstallation = () => {
    try {
      const r = appMobileApi.installerTelechargee();
      setPhase({
        etat: r === "autorisation" ? "autorisation" : "installation",
      });
    } catch (e) {
      setPhase({ etat: "erreur", message: String(e) });
    }
  };
  const enCours = phase.etat === "telechargement";
  const pourcent =
    phase.etat === "telechargement" && phase.progression
      ? Math.round(
          (phase.progression.recu /
            (phase.progression.total ?? version?.taille ?? 1)) *
            100,
        )
      : 0;

  return (
    <>
      <button
        type="button"
        onClick={() => {
          if (phase.etat !== "telechargement")
            setPhase(miseAJour ? { etat: "confirmer" } : { etat: "a-jour", verification: "repos" });
          setOuvert(true);
        }}
        title={miseAJour ? "Une mise à jour de l'app est disponible" : "Version de l'app"}
        aria-label={miseAJour ? "Une mise à jour de l'app est disponible" : "Version de l'app"}
        className={`${CLASSE} ${teinte}`}
      >
        <ArrowUp
          className={`h-5 w-5 ${miseAJour && !clair ? "text-indigo-600 dark:text-indigo-400" : ""}`}
        />
        {miseAJour && (
          <span
            aria-hidden
            className={`absolute top-0.5 right-0.5 h-3 w-3 rounded-full bg-rose-600 ring-2 ${clair ? "ring-white/80" : "ring-surface"}`}
          />
        )}
      </button>
      <Dialog open={ouvert} onOpenChange={(o) => !enCours && setOuvert(o)}>
        <DialogContent
          taille="sm"
          titre={phase.etat === "a-jour" ? "Solo est à jour" : "Mettre à jour l'app ?"}
          fermable={!enCours}
        >
          <DialogBody className="space-y-3 text-sm text-fg">
            {phase.etat === "a-jour" ? (
              <>
                <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 rounded-xl bg-surface2 p-3 text-xs">
                  <dt className="text-muted">Version installée</dt>
                  <dd className="font-medium">construite le {date(__CONSTRUCTION__)}</dd>
                  <dt className="text-muted">Sur la machine</dt>
                  <dd className="font-medium">
                    {version
                      ? `${version.construction ? `construite le ${date(version.construction)}` : "version sans date"} · ${mo(version.taille)}`
                      : lu
                        ? "aucune app construite"
                        : "pas encore vérifié"}
                  </dd>
                </dl>
                <p>
                  {phase.verification === "en-cours"
                    ? "Vérification…"
                    : phase.verification === "echec"
                      ? "La machine ne répond pas : impossible de vérifier pour l'instant."
                      : "Aucune nouvelle mise à jour : tu as la version la plus récente que ta machine propose."}
                </p>
              </>
            ) : (
            <p>
              Une nouvelle version de Solo est prête sur ta machine
              {construite ? ` (construite le ${construite})` : ""}
              {version ? `, ${mo(version.taille)}` : ""}.
            </p>
            )}
            {phase.etat === "confirmer" && (
              <p className="text-muted">
                Elle se télécharge dans l'app, puis Android demande de confirmer
                l'installation. Le jumelage et ce que le téléphone garde hors
                connexion restent.
              </p>
            )}
            {phase.etat === "telechargement" && (
              <div className="space-y-1">
                <div className="h-2 overflow-hidden rounded-full bg-surface2">
                  <div
                    className="h-full bg-indigo-600 transition-all"
                    style={{ width: `${pourcent}%` }}
                  />
                </div>
                <p className="text-xs text-muted">
                  Téléchargement…{" "}
                  {phase.progression
                    ? `${mo(phase.progression.recu)} / ${mo(phase.progression.total ?? version?.taille ?? 0)}`
                    : ""}
                </p>
              </div>
            )}
            {phase.etat === "autorisation" && (
              <p className="text-muted">
                Android demande d'abord d'autoriser Solo à installer des
                applications : active l'option dans le réglage qui vient de
                s'ouvrir, reviens ici, puis appuie sur « Installer ».
              </p>
            )}
            {phase.etat === "installation" && (
              <p className="text-muted">
                L'installateur d'Android a pris le relais : confirme
                l'installation.
              </p>
            )}
            {phase.etat === "erreur" && (
              <p className="text-rose-600">{phase.message}</p>
            )}
          </DialogBody>
          <DialogFooter>
            {!enCours && (
              <Button color="light" size="sm" onClick={() => setOuvert(false)}>
                {phase.etat === "installation" || phase.etat === "a-jour" ? "Fermer" : "Plus tard"}
              </Button>
            )}
            {phase.etat === "a-jour" && (
              <Button
                color="indigo"
                size="sm"
                disabled={phase.verification === "en-cours"}
                onClick={() => void verifier()}
              >
                <RefreshCw
                  className={`mr-1.5 h-4 w-4 ${phase.verification === "en-cours" ? "animate-spin" : ""}`}
                />
                Vérifier
              </Button>
            )}
            {(phase.etat === "confirmer" || phase.etat === "erreur") && (
              <Button
                color="indigo"
                size="sm"
                onClick={() => void mettreAJour()}
              >
                {phase.etat === "erreur" ? "Réessayer" : "Mettre à jour"}
              </Button>
            )}
            {(phase.etat === "autorisation" ||
              phase.etat === "installation") && (
              <Button color="indigo" size="sm" onClick={reessayerInstallation}>
                Installer
              </Button>
            )}
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}

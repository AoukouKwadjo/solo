import { useEffect } from "react";

import { Toaster } from "../components/Toaster";
import { TooltipProvider } from "../components/ui";
import { useCapacitesStore } from "../stores/capacites";
import { useProjetsStore } from "../stores/projects";
import { useCompact } from "../lib/mode-client";
import { dansLAppMobile, fileApi, jumelageNatif } from "../lib/bridge-api";
import { useNotificationsStore } from "../stores/notifications";
import { useJumelageStore } from "../stores/jumelage";
import { brancherNavigateur } from "../stores/windows";
import { suivreLHistorique } from "../stores/ressource";
import { ModaleMajGabarits } from "../features/project-detail/MajGabarits";
import { DialogueSuppression } from "../features/projects/DialogueSuppression";
import { NAVIGATEUR_MOBILE, PageFenetre } from "./PageFenetre";
import { EcranJumelage } from "./EcranJumelage";
import { ListeLarge } from "./ListeLarge";
import { ListeMobile } from "./ListeMobile";
import { ProjetLarge } from "./ProjetLarge";
import { ProjetMobile } from "./ProjetMobile";
import { useRouteMobile } from "./route";
import { useCopieHorsLigne } from "./CopieHorsLigne";

/** Le client web (la PWA) : les mêmes pages que le bureau, dans l'une de deux
 *  coquilles selon la largeur (`useCompact`) :
 *
 *  - **téléphone** — liste en cartes, puis un projet avec ses onglets en
 *    pastilles sous le pouce et ses modules dans un bouton flottant ;
 *  - **écran large** — la liste et la fenêtre de projet du bureau, telles
 *    quelles, moins ce qui agit sur la machine.
 *
 *  Passer de l'une à l'autre (tourner une tablette, élargir la fenêtre) garde
 *  la page : l'adresse est la même.
 *
 *  Tout y est, onglets et actions : ce qui agit sur la machine (lancer, créer,
 *  scanner, ouvrir un dossier…) lui est **proposé** par la file d'attente, et
 *  ne s'exécute qu'une fois confirmé devant elle. Seuls le coffre et la
 *  gestion des appareils restent au bureau (`security.md` n° 4). */
export function AppMobile() {
  // Dans l'app du téléphone (`src-mobile`), on ne sait quel agent joindre
  // qu'après un jumelage ; le navigateur, lui, a sa propre voie (l'ancre du QR
  // code, `lib/appareil.ts`) et n'attend rien.
  const natif = dansLAppMobile();
  const etat = useJumelageStore((s) => s.etat);
  const definir = useJumelageStore((s) => s.definir);

  useEffect(() => {
    if (!natif) return;
    jumelageNatif
      .etat()
      .then(definir)
      .catch(() => definir(null));
  }, [natif, definir]);

  if (natif && etat === "inconnu") return <div className="h-dvh bg-bg" />;
  if (natif && etat === "a-jumeler") return <EcranJumelage />;
  return <ClientWeb />;
}

function ClientWeb() {
  const route = useRouteMobile();
  const chargerCapacites = useCapacitesStore((s) => s.charger);
  const chargerProjets = useProjetsStore((s) => s.charger);
  const compact = useCompact();
  // Dans l'app : la copie hors ligne, reçue d'une traite et tenue à jour.
  useCopieHorsLigne();

  useEffect(() => {
    void chargerCapacites();
    void chargerProjets();
  }, [chargerCapacites, chargerProjets]);

  // Pas de fenêtres ici : « ouvrir la création », « fermer l'assistant »
  // deviennent des changements de page.
  useEffect(() => {
    brancherNavigateur(NAVIGATEUR_MOBILE);
    suivreLHistorique();
    return () => brancherNavigateur(null);
  }, []);

  // Ce qui a été fait hors connexion part dès que la machine est joignable :
  // au démarrage, au retour sur l'app, au retour du réseau.
  const notifier = useNotificationsStore((s) => s.notifier);
  useEffect(() => {
    const envoyer = () => {
      if (fileApi.locale().length === 0) return;
      void fileApi.vider().then((n) => {
        if (n > 0) notifier(`${n} geste(s) fait(s) hors connexion envoyé(s) à ta machine.`, "succes");
      });
    };
    envoyer();
    window.addEventListener("online", envoyer);
    return () => window.removeEventListener("online", envoyer);
  }, [notifier]);

  // Revenir sur l'onglet du navigateur relit la liste : le bureau a pu la
  // changer entre-temps — et envoie ce qui attendait une connexion.
  useEffect(() => {
    const surRetour = () => {
      if (document.visibilityState !== "visible") return;
      void chargerProjets();
      if (fileApi.locale().length > 0) void fileApi.vider();
    };
    document.addEventListener("visibilitychange", surRetour);
    return () => document.removeEventListener("visibilitychange", surRetour);
  }, [chargerProjets]);

  return (
    <TooltipProvider delayDuration={600}>
      {route.page === "fenetre" ? (
        <PageFenetre titre={route.titre} contenu={route.contenu} />
      ) : route.page === "projet" ? (
        compact ? (
          <ProjetMobile
            key={route.projetId}
            projetId={route.projetId}
            module={route.module}
            onglet={route.onglet}
          />
        ) : (
          <ProjetLarge
            key={route.projetId}
            projetId={route.projetId}
            module={route.module}
            onglet={route.onglet}
          />
        )
      ) : compact ? (
        <ListeMobile />
      ) : (
        <ListeLarge />
      )}
      <ModaleMajGabarits />
      <DialogueSuppression />
      <Toaster />
    </TooltipProvider>
  );
}

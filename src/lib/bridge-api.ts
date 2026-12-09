// Point d'entrée unique côté front (règle .claude/rules/code-style.md) : TOUS
// les appels au cœur passent par ce module, jamais d'appel direct dans un
// composant.
//
// Un seul contrat, deux transports (idéation `architecture-noyau`,
// tâche `archi-transport`) :
//   - dans la fenêtre, l'agent est joint en HTTP sur la boucle locale ; son
//     adresse et son jeton sont demandés au shell par IPC ;
//   - dans un navigateur servi par l'agent, l'adresse est l'origine de la page
//     et le jeton y est injecté.
// Les noms de commandes et leurs arguments sont identiques dans les deux cas :
// c'est ce qui permet à la même interface de tourner aux deux endroits.

import { invoke } from "@tauri-apps/api/core";

import { jetonAppareil, oublierJetonAppareil } from "./appareil";
import { modeClient } from "./mode-client";
import { useJumelageStore } from "../stores/jumelage";

import { useNotificationsStore } from "../stores/notifications";
import { useConnaissanceStore } from "../stores/connaissance";
import { useHorsLigneStore, type EtatCopie } from "../stores/horsLigne";

import type {
  Appareil,
  ListeAppareils,
  CommandeEnAttente,
  FileCommandes,
  AuditBd,
  CapacitesAgent,
  Concept,
  ConnexionBd,
  CorpusPersonas,
  Dossier,
  ElementConnaissance,
  VersionFiche,
  FichierGabarit,
  LectureSession,
  SessionTerminal,
  EntreeComposite,
  EtatRecette,
  EtatSquelette,
  Ingredient,
  ImportProjet,
  ImportTableur,
  Instruction,
  InfosSquelette,
  LotComposite,
  MappingTableur,
  Media,
  ModifProjet,
  NouveauProjet,
  Parcours,
  Projet,
  ProjetAvecTags,
  PlanRecette,
  ProjetDetecte,
  Rangement,
  RapportExecution,
  Recette,
  ResultatCommande,
  SecretMeta,
  Sollicitation,
  Tag,
  ValeurMemoire,
  NoteProjet,
  RapportNotes,
  NoeudApercu,
  CibleMention,
} from "../types";
import type {
  Carte,
  Moment,
  MotifOrganisation,
  Proposition,
  Squelette,
} from "../features/presentation/types";

type ContexteAgent = {
  base: string;
  jeton: string;
  /** Dans l'app du téléphone (`src-mobile`) : le jeton est celui d'un
   *  appareil, et un 401 veut dire « révoqué » — il faut rejumeler. */
  appareil?: boolean;
  /** Problème constaté au démarrage par la fenêtre (agent périmé…). */
  avertissement?: string | null;
};

let contexte: Promise<ContexteAgent> | null = null;

/** Vrai dans la fenêtre native, faux dans un navigateur ordinaire. */
function dansLaFenetre(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Vrai dans l'app native du téléphone (`src-mobile`) : une fenêtre Tauri qui
 *  montre le client web. Elle joint l'agent de la machine par Tailscale, avec
 *  le jeton rangé au jumelage. */
export function dansLAppMobile(): boolean {
  return dansLaFenetre() && modeClient() === "mobile";
}

async function resoudreContexte(): Promise<ContexteAgent> {
  // Fenêtre native : le shell sait où écoute l'agent et lit le jeton local.
  if (dansLaFenetre()) {
    const ctx = await invoke<ContexteAgent>("contexte_agent");
    // Montré une fois par session, au premier appel : sans lui, un agent
    // périmé ne se manifeste que par des « commande inconnue » sans explication.
    if (ctx.avertissement) {
      useNotificationsStore.getState().notifier(ctx.avertissement, "erreur");
    }
    return ctx;
  }
  // Téléphone jumelé, ouvert par le réseau privé : son propre jeton, rangé au
  // jumelage (`lib/appareil.ts`). La porte réseau de l'agent ne sert pas
  // `/contexte` — le jeton maître ne sort pas de la machine.
  const jetonTel = jetonAppareil();
  if (jetonTel) return { base: "", jeton: jetonTel };
  // Navigateur : la page vient de l'agent (ou du serveur de développement qui
  // relaie vers lui), donc on reste sur la même origine et on lui demande le
  // jeton. Une page d'une autre origine ne pourrait pas lire cette réponse.
  const reponse = await fetch("/contexte");
  if (!reponse.ok) {
    throw new Error(
      window.location.hostname.startsWith("100.")
        ? "ce téléphone n'est pas jumelé : dans Solo, sur ta machine, ouvre « Mes appareils » et scanne le QR code"
        : "agent injoignable : ouvre l'interface depuis l'agent (http://127.0.0.1:47821)",
    );
  }
  const { jeton } = (await reponse.json()) as { jeton: string };
  return { base: "", jeton };
}

/** Résolu une seule fois par session, puis réutilisé. */
function agent(): Promise<ContexteAgent> {
  if (!contexte) contexte = resoudreContexte();
  return contexte;
}

/**
 * Appelle une commande du contrat. Le nom et les arguments sont exactement ceux
 * de l'IPC d'origine — le dispatcher de l'agent accepte les clés en camelCase.
 */
/** Un **geste** de la personne (lancer, committer, ouvrir un terminal…), par
 *  opposition à une lecture automatique. Sur un appareil jumelé, un geste qui
 *  demande la machine n'est pas refusé : il lui est **proposé**, et attend
 *  qu'on le confirme devant elle (Historique › File d'attente). */
export interface Geste {
  /** Ce que la personne a voulu faire, tel que la machine le montrera. */
  action: string;
  projetId?: number;
}

/** Le geste n'a pas été exécuté ici : il attend une confirmation sur la
 *  machine, ou une connexion. Pas une erreur — les notifications l'affichent
 *  comme un message temporaire (`stores/notifications.ts`). */
export class MiseEnFile extends Error {
  override name = "MiseEnFile";
}

/** L'appareil ne joint pas la machine, et ce n'était pas un geste à garder. Un
 *  message temporaire, pas une erreur à fermer. */
export class HorsConnexion extends Error {
  override name = "HorsConnexion";
}

/** Un geste fait hors connexion, gardé sur l'appareil jusqu'à la reprise. */
export interface GesteGarde {
  commande: string;
  args: Record<string, unknown>;
  geste: Geste;
  garde_le: string;
}

const CLE_FILE_LOCALE = "solo-file-locale";

function lireFileLocale(): GesteGarde[] {
  try {
    const l: unknown = JSON.parse(localStorage.getItem(CLE_FILE_LOCALE) ?? "[]");
    return Array.isArray(l) ? (l as GesteGarde[]) : [];
  } catch {
    return [];
  }
}

function ecrireFileLocale(l: GesteGarde[]): void {
  localStorage.setItem(CLE_FILE_LOCALE, JSON.stringify(l));
  // Les écrans qui montrent la file (Historique) se relisent.
  window.dispatchEvent(new Event(CLE_FILE_LOCALE));
}

/** Sur un appareil jumelé (navigateur ou app) : ce qui est hors connexion se
 *  garde, ce qui demande la machine se propose. */
function surAppareil(): boolean {
  return jetonAppareil() !== null || dansLAppMobile();
}

async function appeler<T>(
  commande: string,
  args: Record<string, unknown> = {},
  geste?: Geste,
  horsConnexion: "garder" | "echouer" = "garder",
): Promise<T> {
  const { base, jeton } = await agent();
  // L'intention voyage dans l'adresse : le corps reste exactement les
  // arguments de la commande, ceux que la machine exécutera.
  const intention = geste
    ? `?${new URLSearchParams({
        action: geste.action,
        ...(geste.projetId !== undefined ? { projet: String(geste.projetId) } : {}),
      })}`
    : "";
  let reponse: Response;
  try {
    reponse = await fetch(`${base}/ipc/${commande}${intention}`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "X-Bridge-Token": jeton,
      },
      body: JSON.stringify(args),
      // Au téléphone, une machine injoignable par Tailscale ne répond pas vite
      // « non » : sans borne, une lecture attendait la fin du délai TCP avant
      // que la copie hors ligne prenne le relais.
      signal: !geste && dansLAppMobile() ? AbortSignal.timeout(DELAI_APPAREIL_MS) : undefined,
    });
  } catch (e) {
    if (!surAppareil()) throw e;
    if (geste && horsConnexion === "garder") {
      ecrireFileLocale([
        ...lireFileLocale(),
        { commande, args, geste, garde_le: new Date().toISOString() },
      ]);
      throw new MiseEnFile(
        `Hors connexion : « ${geste.action} » est gardé sur ce téléphone et sera envoyé à ta machine à la reprise.`,
      );
    }
    // Dans l'app : la copie répond, par le même répartiteur que l'agent.
    if (!geste && dansLAppMobile()) {
      try {
        const v = await invoke<T>("ipc_local", { commande, args });
        useHorsLigneStore.getState().servi(true);
        return v;
      } catch {
        // Pas de copie, ou une commande que la copie ne sait pas servir.
      }
    }
    throw new HorsConnexion(
      "Hors connexion : ta machine n'est pas joignable pour l'instant (Tailscale actif des deux côtés ?).",
    );
  }
  if (dansLAppMobile()) useHorsLigneStore.getState().servi(false);
  const texte = await reponse.text();
  if (reponse.status === 202) {
    const r = JSON.parse(texte) as { libelle: string };
    throw new MiseEnFile(
      `« ${r.libelle} » envoyé à ta machine : à confirmer là-bas, dans Historique › File d'attente.`,
    );
  }
  if (reponse.status === 401 && dansLAppMobile()) {
    // Révoqué depuis la machine : l'app oublie le jumelage et remontre
    // l'écran de jumelage.
    await invoke("oublier_jumelage").catch(() => undefined);
    contexte = null;
    useJumelageStore.getState().definir(null);
    throw new Error(
      "ce téléphone n'est plus jumelé (accès révoqué) : rescanne le QR code depuis Solo sur ta machine",
    );
  }
  if (reponse.status === 401 && jetonAppareil()) {
    // Révoqué depuis la machine : le jeton ne rouvrira plus rien.
    oublierJetonAppareil();
    contexte = null;
    throw new Error(
      "ce téléphone n'est plus jumelé (accès révoqué) : rescanne le QR code depuis Solo sur ta machine",
    );
  }
  if (!reponse.ok) {
    // L'agent renvoie le message d'erreur en clair, comme le faisait `invoke`.
    throw new Error(texte || `échec de ${commande} (${reponse.status})`);
  }
  return (texte ? JSON.parse(texte) : undefined) as T;
}

/** Le jumelage de l'app native du téléphone (`src-mobile`) — des capacités du
 *  client, pas des commandes de l'agent : elles restent dans l'app. */
export const jumelageNatif = {
  /** L'agent jumelé (`http://100.x:47821`), ou `null`. */
  etat: (): Promise<string | null> => invoke("etat_jumelage"),
  /** Range le jumelage lu dans un QR code, ou une adresse collée. */
  jumeler: async (adresse: string): Promise<string> => {
    const base = await invoke<string>("jumeler", { adresse });
    contexte = null;
    return base;
  },
  oublier: async (): Promise<void> => {
    await invoke("oublier_jumelage");
    contexte = null;
  },
  /** Ouvre la caméra et rend le texte du QR code. Le plugin n'est chargé
   *  qu'ici : il ne pèse ni sur le bureau, ni sur la PWA. */
  scanner: async (): Promise<string> => {
    const s = await import("@tauri-apps/plugin-barcode-scanner");
    let permission = await s.checkPermissions();
    if (permission !== "granted") permission = await s.requestPermissions();
    if (permission !== "granted") {
      throw new Error("sans la caméra, colle l'adresse du QR code ci-dessous");
    }
    const lu = await s.scan({ formats: [s.Format.QRCode] });
    return lu.content;
  },
};

/** Le délai au-delà duquel une lecture faite au téléphone passe à la copie. */
const DELAI_APPAREIL_MS = 8000;

/** La copie hors ligne de l'app du téléphone : reçue **d'une traite** de
 *  l'agent (ce qui voyage, et rien d'autre — `solo_core::instantane`), lue
 *  quand la machine ne répond pas. */
export const copieApi = {
  etat: (): Promise<EtatCopie | null> => invoke("etat_copie"),
  /** Demande la copie à la machine et remplace celle du téléphone. */
  actualiser: async (): Promise<EtatCopie> => {
    const magasin = useHorsLigneStore.getState();
    magasin.definirEnCours(true);
    try {
      // L'app la télécharge elle-même, en flux vers le disque : passés par la
      // page, les octets bloquaient l'interface 8 s à chaque ouverture.
      const etat = await invoke<EtatCopie>("actualiser_copie");
      magasin.definirCopie(etat);
      magasin.servi(false);
      return etat;
    } finally {
      useHorsLigneStore.getState().definirEnCours(false);
    }
  },
};

/** L'APK que l'agent sert (`npm run mobile:apk`), et sa construction. */
export interface VersionAppMobile {
  /** Chemin de téléchargement, relatif à l'agent (`/solo.apk`). */
  chemin: string;
  /** L'identité de l'interface qu'il embarque (`__CONSTRUCTION__`). */
  construction: number | null;
  taille: number;
}

/** L'app Android : savoir s'il y en a une, et si elle est plus récente que
 *  celle-ci. Ouvert aux appareils jumelés. */
export const appMobileApi = {
  version: (): Promise<VersionAppMobile | null> => appeler("app_mobile"),
  /** L'adresse complète de téléchargement, depuis l'agent joint. */
  adresse: async (chemin: string): Promise<string> => `${(await agent()).base}${chemin}`,
  /** Dans un navigateur : la page télécharge l'APK, simplement. */
  telecharger: async (adresse: string): Promise<void> => {
    window.location.href = adresse;
  },
  /** Dans l'app : télécharge la mise à jour **dans l'app** (sans navigateur),
   *  puis confie l'APK à l'installateur d'Android. `autorisation` : Android
   *  demande d'abord d'autoriser Solo à installer des apps (réglage ouvert) —
   *  rappeler `installerTelechargee` une fois autorisé. */
  installer: async (
    chemin: string,
    onProgression?: (p: ProgressionMaj) => void,
  ): Promise<"ok" | "autorisation"> => {
    const { listen } = await import("@tauri-apps/api/event");
    const arreter = await listen<ProgressionMaj>("maj-progression", (e) => onProgression?.(e.payload));
    try {
      await invoke("telecharger_mise_a_jour", { chemin });
    } finally {
      arreter();
    }
    return appMobileApi.installerTelechargee();
  },
  /** Relance l'installateur d'Android sur l'APK déjà téléchargé. */
  installerTelechargee: (): "ok" | "autorisation" => {
    const android = (window as unknown as { SoloAndroid?: { installer(): string } }).SoloAndroid;
    if (!android) throw new Error("l'installation se fait dans l'app Android");
    const r = android.installer();
    if (r === "absent") throw new Error("la mise à jour téléchargée est introuvable : réessaie");
    return r === "autorisation" ? "autorisation" : "ok";
  },
};

/** Un événement de la reconnaissance vocale d'Android (`MainActivity.Voix`). */
export type EvenementVoix =
  | { type: "pret" }
  | { type: "partiel"; texte: string }
  | { type: "resultat"; hypotheses: { texte: string; confiance: number }[] }
  | { type: "arret"; raison: string }
  | { type: "erreur"; raison: string };

interface PasserelleVoix {
  disponible(): boolean;
  demarrer(vocabulaire: string): string;
  arreter(): void;
}

function passerelleVoix(): PasserelleVoix | null {
  return (window as unknown as { SoloVoix?: PasserelleVoix }).SoloVoix ?? null;
}

/** La reconnaissance vocale **d'Android**, dans l'app du téléphone : Solo la
 *  règle (français, sur l'appareil d'abord, cinq propositions, vocabulaire) et
 *  choisit parmi ses propositions ; il n'embarque aucun modèle. */
export const voixApi = {
  disponible: (): boolean => {
    try {
      return passerelleVoix()?.disponible() ?? false;
    } catch {
      return false;
    }
  },
  /** `"autorisation"` : Android demande le micro, l'écoute part si on accepte. */
  demarrer: (vocabulaire: string[]): "ok" | "autorisation" | "indisponible" => {
    const p = passerelleVoix();
    if (!p) return "indisponible";
    const r = p.demarrer(JSON.stringify(vocabulaire));
    return r === "ok" || r === "autorisation" ? r : "indisponible";
  },
  arreter: (): void => passerelleVoix()?.arreter(),
  ecouter: (rappel: (e: EvenementVoix) => void): (() => void) => {
    const surEvenement = (e: Event) => rappel((e as CustomEvent<EvenementVoix>).detail);
    window.addEventListener("solo-voix", surEvenement);
    return () => window.removeEventListener("solo-voix", surEvenement);
  },
};

/** L'avancement du téléchargement d'une mise à jour, dans l'app. */
export interface ProgressionMaj {
  recu: number;
  total: number | null;
}

/** La file des gestes proposés par un appareil. Lister est ouvert aux
 *  appareils ; confirmer et refuser, à la machine seulement. */
export const fileApi = {
  lister: (): Promise<FileCommandes> => appeler("lister_file_commandes"),
  /** Exécute la commande telle qu'elle a été proposée. */
  confirmer: (id: number): Promise<CommandeEnAttente> => appeler("confirmer_commande", { id }),
  refuser: (id: number): Promise<CommandeEnAttente> => appeler("refuser_commande", { id }),
  /** Ce que cet appareil a gardé hors connexion. */
  locale: lireFileLocale,
  retirerLocale: (garde_le: string): void =>
    ecrireFileLocale(lireFileLocale().filter((g) => g.garde_le !== garde_le)),
  /** Envoie à la machine ce qui a été gardé hors connexion. S'arrête à la
   *  première coupure : le reste attend la prochaine reprise. Rend le nombre
   *  de gestes envoyés. */
  vider: async (): Promise<number> => {
    let envoyes = 0;
    for (const g of lireFileLocale()) {
      try {
        await appeler(g.commande, g.args, g.geste, "echouer");
      } catch (e) {
        if (e instanceof HorsConnexion) break;
        // Proposé (202) ou refusé par l'agent : dans les deux cas il a quitté
        // le téléphone — le refus est dit par la notification de l'appelant.
        if (!(e instanceof MiseEnFile)) {
          useNotificationsStore.getState().notifier(`« ${g.geste.action} » : ${String(e)}`, "erreur");
        }
      }
      ecrireFileLocale(lireFileLocale().filter((x) => x.garde_le !== g.garde_le));
      envoyes += 1;
    }
    return envoyes;
  },
};

/** Les appareils jumelés (accès mobile par Tailscale). Réservé à la machine :
 *  la porte réseau de l'agent refuse ces commandes à un appareil. */
export const appareilsApi = {
  /** Crée l'appareil et rend l'adresse du QR code — le jeton y est, une fois. */
  jumeler: (nom: string): Promise<{ appareil: Appareil; adresse: string }> =>
    appeler("jumeler_appareil", { nom }),
  lister: (): Promise<ListeAppareils> =>
    appeler("lister_appareils"),
  revoquer: (id: number): Promise<void> => appeler("revoquer_appareil", { id }),
};

export const projetsApi = {
  lister: (): Promise<Projet[]> => appeler("lister_projets"),

  listerAvecTags: (): Promise<ProjetAvecTags[]> =>
    appeler("lister_projets_avec_tags"),

  obtenir: (id: number): Promise<Projet | null> =>
    appeler("obtenir_projet", { id }),

  creer: (nouveau: NouveauProjet): Promise<Projet> =>
    appeler("creer_projet", { nouveau }),

  modifier: (id: number, modif: ModifProjet): Promise<Projet> =>
    appeler("modifier_projet", { id, modif }),

  /** Supprime définitivement un projet **de la corbeille**, de Solo seulement
   *  (son dossier sur le disque reste). Depuis un appareil : proposé à la
   *  machine. */
  supprimer: (id: number, geste: Geste): Promise<void> =>
    appeler("supprimer_projet", { id }, geste),

  assignerTag: (projetId: number, libelle: string): Promise<Tag> =>
    appeler("assigner_tag", { projetId, libelle }),

  retirerTag: (projetId: number, tagId: number): Promise<void> =>
    appeler("retirer_tag", { projetId, tagId }),
};

// Dossiers d'organisation du bureau (hiérarchie pour ranger les projets).
export const dossiersApi = {
  lister: (): Promise<Dossier[]> => appeler("lister_dossiers"),

  creer: (nom: string, parentId?: number | null): Promise<Dossier> =>
    appeler("creer_dossier_projet", {
      nouveau: { nom, parent_id: parentId ?? null },
    }),

  renommer: (id: number, nom: string): Promise<Dossier> =>
    appeler("renommer_dossier", { id, nom }),

  supprimer: (id: number): Promise<void> => appeler("supprimer_dossier", { id }),

  /** Ajoute un projet à un dossier (un projet peut être rangé dans plusieurs). */
  ajouterProjet: (projetId: number, dossierId: number): Promise<void> =>
    appeler("ajouter_projet_dossier", { projetId, dossierId }),

  /** Retire un projet d'un dossier (ses autres rangements restent). */
  retirerProjet: (projetId: number, dossierId: number): Promise<void> =>
    appeler("retirer_projet_dossier", { projetId, dossierId }),

  /** Remplace l'ensemble des dossiers d'un projet (liste vide = racine). */
  definirDossiers: (projetId: number, dossierIds: number[]): Promise<void> =>
    appeler("definir_dossiers_projet", { projetId, dossierIds }),
};

// Connaissance ingérée (Context Engine).
/** Après une ingestion, les pages restées montées du projet rechargent leur
 *  connaissance (`stores/connaissance.ts`). */
function apresIngestion<T>(projetId: number, p: Promise<T>): Promise<T> {
  return p.then((r) => {
    useConnaissanceStore.getState().signaler(projetId);
    return r;
  });
}

export const connaissanceApi = {
  lister: (projetId: number): Promise<ElementConnaissance[]> =>
    appeler("lister_connaissance", { projetId }),

  /** Ingère depuis le dossier `.solo/` du projet (chemin déjà connu). */
  ingererProjet: (projetId: number): Promise<number> =>
    apresIngestion(projetId, appeler("ingerer_projet_connaissance", { projetId })),

  /** Ingère uniquement une catégorie (`.solo/<categorie>/`) — synchro ciblée. */
  ingererCategorie: (projetId: number, categorie: string): Promise<number> =>
    apresIngestion(projetId, appeler("ingerer_categorie_connaissance", { projetId, categorie })),

  /** Les versions de `.solo/fiche.md` : une par synchronisation qui l'a
   *  changée, la plus récente d'abord (relues dans les ingestions). */
  versionsFiche: (projetId: number): Promise<VersionFiche[]> =>
    appeler("versions_fiche", { projetId }),

  /** Saisie directe : un texte devient un élément, sans fichier ni chemin
   *  (spécimen 1 du Socle, `archi-source-saisie`). `code` rend la saisie
   *  citable par un bloc `relations`. Renvoie l'id de l'élément. */
  saisir: (
    projetId: number,
    saisie: {
      texte: string;
      typeCode?: string;
      titre?: string;
      code?: string;
    },
  ): Promise<number> =>
    apresIngestion(projetId, appeler("saisir_connaissance", { projetId, ...saisie })),

  /** Importe une feuille délimitée : **une** entrée, N éléments (spécimen 2,
   *  `archi-source-tableur`). Le mapping est déclaré, jamais deviné ; une
   *  colonne non réclamée n'entre pas et laisse une anomalie. */
  importerTableur: (
    projetId: number,
    contenu: string,
    mapping: MappingTableur,
  ): Promise<ImportTableur> =>
    apresIngestion(projetId, appeler("importer_tableur", { projetId, contenu, mapping })),

  /** Fait entrer un lot cohésif en **une** entrée : ses membres se référencent
   *  entre eux et sont désignés `<lot>/<membre>` (spécimen 3,
   *  `archi-entree-composite`). */
  ingererComposite: (
    projetId: number,
    lot: LotComposite,
  ): Promise<EntreeComposite> =>
    apresIngestion(projetId, appeler("ingerer_composite", { projetId, lot })),

  /** Résout les relations transverses (module Idéation) écrites en blocs
   *  `relations` → arêtes `element_relation`. À appeler après une ingestion
   *  ciblée ; `ingererProjet` le fait déjà. Renvoie le nombre de liens créés. */
  resoudreRelations: (projetId: number): Promise<number> =>
    apresIngestion(projetId, appeler("resoudre_relations", { projetId })),

  /** Génère le squelette d'un projet (scaffolding). `cible` : `"solo"`,
   *  `"claude"`, ou omis = les deux. N'écrase pas l'existant. */
  genererSquelette: (
    infos: InfosSquelette,
    cible?: "solo" | "claude",
    geste?: Geste,
  ): Promise<void> =>
    appeler("generer_squelette_projet", { infos, cible: cible ?? null }, geste),

  /** Présence des dossiers `.solo/` et `.claude/` à la racine du projet. */
  etatSquelette: (chemin: string): Promise<EtatSquelette> =>
    appeler("etat_squelette_projet", { chemin }),

  /** Ce que la mise à jour des gabarits de `.claude/` ferait, sans rien écrire. */
  comparerGabarits: (projetId: number): Promise<FichierGabarit[]> =>
    appeler("comparer_gabarits_projet", { projetId }),

  /** Remplace les fichiers de `.claude/` venus des gabarits par leur version
   *  actuelle et laisse une note à Claude. `.solo/` n'est pas touché. */
  mettreAJourGabarits: (projetId: number, geste?: Geste): Promise<FichierGabarit[]> =>
    appeler("maj_gabarits_projet", { projetId }, geste),
};

// Audit temps réel d'une base de projet (non persisté).
export const bdApi = {
  auditer: (projetId: number, connexion: ConnexionBd): Promise<AuditBd> =>
    appeler("auditer_base", { projetId, connexion }),
};

// Médias gérés par Solo (fichiers uploadés : icônes, pièces jointes).
export const mediaApi = {
  /** Définit l'icône d'un projet depuis un fichier image local. */
  definirIcone: (projetId: number, chemin: string): Promise<Media> =>
    appeler("definir_icone_projet", { projetId, chemin }),

  retirerIcone: (projetId: number): Promise<void> =>
    appeler("retirer_icone_projet", { projetId }),

  ajouter: (
    projetId: number | null,
    collection: string,
    chemin: string,
  ): Promise<Media> =>
    appeler("ajouter_media", { projetId, collection, chemin }),

  lister: (projetId: number): Promise<Media[]> =>
    appeler("lister_media", { projetId }),

  supprimer: (id: number): Promise<void> => appeler("supprimer_media", { id }),
};

// Vault (module 1) : secrets chiffrés (valeur chiffrée au repos, clé au keyring OS).
export const vaultApi = {
  /** Crée/met à jour un secret chiffré. */
  definir: (
    projetId: number,
    cle: string,
    valeur: string,
    libelle?: string | null,
  ): Promise<void> =>
    appeler("definir_secret", { projetId, cle, valeur, libelle: libelle ?? null }),

  /** Valeur déchiffrée d'un secret (à ne pas persister côté UI). */
  obtenir: (projetId: number, cle: string): Promise<string> =>
    appeler("obtenir_secret", { projetId, cle }),

  /** Métadonnées des secrets d'un projet (sans les valeurs). */
  lister: (projetId: number): Promise<SecretMeta[]> =>
    appeler("lister_secrets", { projetId }),

  supprimer: (projetId: number, cle: string): Promise<void> =>
    appeler("supprimer_secret", { projetId, cle }),

  /** Garde une clé sur la machine, ou la rend lisible au téléphone. */
  definirPortee: (projetId: number, cle: string, machineSeulement: boolean): Promise<void> =>
    appeler("definir_portee_secret", { projetId, cle, machineSeulement }),
};

/** Une valeur du coffre scellée pour la clé de lecture d'un appareil. */
export interface LectureScellee {
  cle: string;
  nonce: string;
  chiffre: string;
}

/** Une clé du coffre vue du téléphone : son nom, jamais sa valeur. */
export interface CleLisible {
  cle: string;
  libelle: string | null;
  lisible: boolean;
}

/** Le coffre lu au téléphone — seulement par la porte Tailscale, avec un
 *  jeton d'appareil (`solo-agent/src/lecture.rs`). */
export const coffreAppareilApi = {
  enregistrerCle: (cle: string): Promise<boolean> => appeler("enregistrer_cle_lecture", { cle }),
  cles: (projetId: number): Promise<{ cleEnregistree: boolean; cles: CleLisible[] }> =>
    appeler("cles_lisibles", { projetId }),
  lire: (projetId: number, cle: string): Promise<LectureScellee> => appeler("lire_secret", { projetId, cle }),
};

// Découverte de projets (scan d'un répertoire).
export const scanApi = {
  scanner: (racine: string, geste?: Geste): Promise<ProjetDetecte[]> =>
    appeler("scanner_repertoire", { racine }, geste),

  importer: (projets: ImportProjet[]): Promise<number> =>
    appeler("importer_projets", { projets }),
};

// Command Runner (module 3) : exécuter des commandes, lancer des apps, ouvrir.
export const runnerApi = {
  executer: (commande: string, cwd?: string): Promise<ResultatCommande> =>
    appeler("executer_commande", { commande, cwd }),

  /** Une commande lancée par la personne (git commit, push…) : sur un appareil,
   *  elle est proposée à la machine. */
  executerGeste: (commande: string, cwd: string | undefined, geste: Geste): Promise<ResultatCommande> =>
    appeler("executer_commande", { commande, cwd }, geste),

  lancerApp: (programme: string, args?: string[], cwd?: string, geste?: Geste): Promise<void> =>
    appeler("lancer_app", { programme, args, cwd }, geste),

  /** Lance une commande shell détachée (élément d'une séquence de lancement). */
  lancerCommande: (commande: string, cwd?: string, geste?: Geste): Promise<void> =>
    appeler("lancer_commande", { commande, cwd }, geste),

  ouvrirChemin: (cible: string, geste?: Geste): Promise<void> =>
    appeler("ouvrir_chemin", { cible }, geste),

  /** Crée un dossier (et ses parents) — préparation de l'espace de travail. */
  creerDossier: (chemin: string, geste?: Geste): Promise<void> =>
    appeler("creer_dossier", { chemin }, geste),

  /** Ouvre une nouvelle fenêtre terminal exécutant une commande (scaffolding). */
  ouvrirTerminal: (commande: string, cwd?: string, geste?: Geste): Promise<void> =>
    appeler("ouvrir_terminal", { commande, cwd }, geste),
};

// Sessions de terminal : une commande dont l'agent garde la sortie, lue en
// temps réel par l'onglet Lancement › Exécution.
export const terminalApi = {
  /** Démarre une commande et rend l'id de sa session. */
  demarrer: (titre: string, commande: string, cwd?: string, geste?: Geste): Promise<number> =>
    appeler("demarrer_session", { titre, commande, cwd }, geste),

  lister: (): Promise<SessionTerminal[]> => appeler("lister_sessions", {}),

  /** Les lignes de rang `>= depuis`. */
  lire: (id: number, depuis: number): Promise<LectureSession> =>
    appeler("lire_session", { id, depuis }),

  /** Arrête le processus et ses descendants. */
  arreter: (id: number): Promise<void> => appeler("arreter_session", { id }),

  /** Retire la session (l'arrête d'abord si elle tourne). */
  fermer: (id: number): Promise<void> => appeler("fermer_session", { id }),
};

// Ce dont l'agent joint est capable — annoncé par lui, jamais supposé ici
// (tâche d'idéation `archi-capacites`).
export const capacitesApi = {
  lire: (): Promise<CapacitesAgent> => appeler("capacites"),
};

// Vocabulaire contrôlé des ingrédients (`archi-concept-vocabulaire`).
// Contrairement aux types de connaissance, qui naissent à l'entrée d'un élément,
// un concept ne s'obtient que par déclaration — et un code inconnu est refusé.
export const conceptsApi = {
  lister: (): Promise<Concept[]> => appeler("lister_concepts"),

  /** Déclare (ou précise) un concept. Le code suit une forme imposée :
   *  minuscules, chiffres, séparés par `-` ou `.`. */
  declarer: (concept: {
    code: string;
    libelle?: string;
    description?: string;
    ordre?: number;
  }): Promise<Concept> => appeler("declarer_concept", { ...concept }),

  /** Retire un concept du vocabulaire actif (désactivation, pas suppression). */
  retirer: (code: string): Promise<void> => appeler("retirer_concept", { code }),
};

// Recettes et mémoire (`archi-recette`) : décider devient comparer. Une recette
// énumère ce qu'elle exige, la mémoire dit ce qui est connu, `etat` soustrait.
export const recettesApi = {
  lister: (): Promise<Recette[]> => appeler("lister_recettes"),

  /** Déclare (ou redéclare) une recette. Les ingrédients sont **remplacés** :
   *  une déclaration dit ce qui est, pas ce qu'on ajoute. Produit et
   *  ingrédients doivent viser des concepts déclarés. */
  declarer: (recette: {
    code: string;
    produit: string;
    libelle?: string;
    description?: string;
    ingredients?: Ingredient[];
  }): Promise<Recette> => appeler("declarer_recette", { ...recette }),

  retirer: (code: string): Promise<void> =>
    appeler("retirer_recette", { code }),

  /** Ce qui manque à cette recette pour ce projet. */
  etat: (projetId: number, code: string): Promise<EtatRecette> =>
    appeler("etat_recette", { projetId, code }),

  /** Ce qui manque **et par où l'obtenir**. `moment` inverse la priorité des
   *  deux coûts : `repos` épargne la machine, `execution` épargne l'attention. */
  plan: (
    projetId: number,
    code: string,
    moment?: "repos" | "execution",
  ): Promise<PlanRecette> =>
    appeler("plan_recette", { projetId, code, moment: moment ?? "repos" }),

  /** L'instruction à donner quand personne ne sait livrer un ingrédient
   *  (`archi-prompt`). Une impasse devient une action utile. */
  instruction: (
    projetId: number,
    code: string,
    moment?: "repos" | "execution",
  ): Promise<Instruction> =>
    appeler("instruction_recette", { projetId, code, moment: moment ?? "repos" }),

  /** Relit une réponse au format déclaré et range ce qui est rangeable. */
  rangerReponse: (
    projetId: number,
    code: string,
    reponse: string,
  ): Promise<Rangement> =>
    appeler("ranger_reponse", { projetId, code, reponse }),

  /** **Déroule** une recette prête (le dernier maillon). Sans `confirme`, une
   *  recette contenant un verbe irréversible n'exécute **rien** et renvoie la
   *  liste de ce qui serait fait (`security.md` §6). */
  executer: (
    projetId: number,
    code: string,
    confirme = false,
  ): Promise<RapportExecution> =>
    appeler("executer_recette", { projetId, code, confirme }),

  /** Transforme le plan en questions ouvertes (idempotent : rien ne s'empile). */
  preparer: (
    projetId: number,
    code: string,
    moment?: "repos" | "execution",
  ): Promise<Sollicitation[]> =>
    appeler("preparer_recette", { projetId, code, moment: moment ?? "repos" }),
};

// Questions et propositions (`archi-questions`) : la seule voie qui ne se
// dégrade sur aucun support. Répondre range la réponse en mémoire.
export const sollicitationsApi = {
  lister: (projetId: number, statut?: string): Promise<Sollicitation[]> =>
    appeler("lister_sollicitations", { projetId, statut: statut ?? null }),

  poser: (
    projetId: number,
    demande: { concept: string; libelle?: string; recette?: string },
  ): Promise<Sollicitation> =>
    appeler("poser_sollicitation", { projetId, ...demande }),

  repondre: (id: number, reponse: string): Promise<Sollicitation> =>
    appeler("repondre_sollicitation", { id, reponse }),

  /** « Pas maintenant » : la demande est close sans valeur, et conservée. Une
   *  demande déclarée non reportable la refuse. */
  refuser: (id: number): Promise<Sollicitation> =>
    appeler("refuser_sollicitation", { id }),

  /** Rouvre une demande refusée — geste explicite, jamais automatique. */
  rouvrir: (id: number): Promise<Sollicitation> =>
    appeler("rouvrir_sollicitation", { id }),
};

// Ce que Solo sait déjà d'un projet, concept par concept.
/** Les personas du projet : corpus ingérés (`.solo/personas/`) puis rapports
 *  trouvés sur le disque du projet (`reports/*persona*.md`, `docs/`). */
export const personasApi = {
  lister: (projetId: number): Promise<CorpusPersonas[]> =>
    appeler("personas_projet", { projetId }),
};

export const memoireApi = {
  lister: (projetId: number): Promise<ValeurMemoire[]> =>
    appeler("lister_memoire", { projetId }),

  /** Écrit (ou remplace) une valeur connue. Le concept doit être déclaré. */
  noter: (
    projetId: number,
    concept: string,
    valeur: string,
    origine?: string,
  ): Promise<void> =>
    appeler("noter_valeur", { projetId, concept, valeur, origine }),

  /** Efface une valeur : la question redevient ouverte. */
  oublier: (projetId: number, concept: string): Promise<void> =>
    appeler("oublier_valeur", { projetId, cle: concept }),
};

// Parcours du disque de la machine : la voie « déporter » quand le client n'a
// pas de sélecteur de fichiers natif.
export const disqueApi = {
  parcourir: (
    chemin?: string | null,
    options?: { dossiersSeulement?: boolean; extensions?: string[] },
  ): Promise<Parcours> =>
    appeler("parcourir_dossier", {
      chemin: chemin ?? null,
      dossiersSeulement: options?.dossiersSeulement ?? false,
      extensions: options?.extensions ?? [],
    }),
};

// Ce qui n'est pas entré en silence (`archi-id-validation`) et ce qui a été
// confié au projet (`archi-fichier-depot`). Deux groupes que la couche de
// présentation consomme et qui n'avaient pas encore de façade côté client.
export const anomaliesApi = {
  lister: (projetId: number): Promise<
    Array<{
      id: number;
      genre: string;
      sujet: string | null;
      detail: string | null;
      cree_le: string;
    }>
  > => appeler("lister_anomalies", { projetId }),

  compter: (projetId: number): Promise<number> =>
    appeler("compter_anomalies", { projetId }),
};

export const assetsApi = {
  lister: (projetId: number): Promise<
    Array<{
      id: number;
      nom: string;
      chemin: string;
      type_mime: string;
      taille: number;
      etat: string;
      parce_que: string;
    }>
  > => appeler("lister_assets", { projetId }),

  /** Ceux qui ne sont que sur cette machine — le dépôt n'en est pas la référence. */
  seulementLocaux: (projetId: number): Promise<unknown[]> =>
    appeler("assets_seulement_locaux", { projetId }),
};

// Couche de présentation (idéation `intrafassage`).
//
// Le cœur décide, le client rend. Ces commandes ne renvoient jamais de
// composant : elles renvoient des **noms de cibles** que le registre du client
// sait relire (`intra-composant-nomme`).
//
// `capacites` est ce que **cet écran** sait afficher — distinct des capacités de
// l'agent, qui disent ce que la machine sait faire.
export const presentationApi = {
  /** Le squelette d'un projet ouvert : modules → pages → composants. */
  squelette: (
    projetId: number,
    moment: Moment,
    capacites: string[],
  ): Promise<Squelette> =>
    appeler("squelette_projet", { projetId, moment, capacites }),

  /** Le graphe lui-même, avec ses distances réelles. */
  carte: (
    projetId: number,
    moment: Moment,
    capacites: string[],
  ): Promise<Carte> => appeler("carte_projet", { projetId, moment, capacites }),

  /** Les degrés de séparation, sujet par sujet. */
  distances: (projetId: number): Promise<unknown[]> =>
    appeler("distances_projet", { projetId }),

  /** Le catalogue des modules admis, avec le problème que chacun règle. */
  catalogueModules: (): Promise<unknown[]> => appeler("catalogue_modules"),

  /** Les groupes de projets déclarés. */
  groupes: (): Promise<unknown[]> => appeler("lister_groupes"),

  /** Le vocabulaire des sujets présentables. */
  sujets: (): Promise<unknown[]> => appeler("lister_sujets"),

  /** Le contexte **local** d'une page : ce qu'elle déclare montrer, après
   *  cascade socle → projet (`intra-contexte-local`). */
  contexteLocalPage: (
    projetId: number,
    module: string,
    page: string,
  ): Promise<unknown[]> =>
    appeler("contexte_local_page", { projetId, module, page }),

  /** Les pages déclarées d'un module, après la même cascade. */
  pagesDuModule: (projetId: number, module: string): Promise<unknown[]> =>
    appeler("pages_du_module", { projetId, module }),

  /** Compte un geste : ouvert, retenu ou abandonné (`intra-observation-usage`).
   *  Trois compteurs incrémentés côté cœur — jamais une ligne par affichage.
   *  Ne renvoie rien et n'est jamais attendu : compter ne doit pas ralentir. */
  noterUsage: (
    niveau: "module" | "page" | "composant" | "vue",
    cible: string,
    projetId: number,
    issue: "ouvert" | "retenu" | "abandonne",
  ): Promise<void> =>
    appeler("noter_usage", { niveau, cible, projetId, issue }),

  /** Clôt une invitation (`intra-module-invite`) : `vue` ou `close`. */
  cloreInvitation: (id: number, statut: "vue" | "close"): Promise<void> =>
    appeler("clore_invitation", { id, statut }),

  /** Les motifs d'usage qui contredisent l'organisation. Constatent, ne
   *  décident rien (`intra-pattern-organisation`). */
  motifs: (projetId: number): Promise<MotifOrganisation[]> =>
    appeler("motifs_projet", { projetId }),

  /** Propose ce qu'un motif autorise — **une seule à la fois**, par le canal
   *  des demandes, donc soumise au budget d'interruptions. */
  proposerOrganisation: (projetId: number): Promise<Proposition[]> =>
    appeler("proposer_organisation", { projetId }),

  /** La personne tranche : « ce projet », « tout le groupe » ou « non ». */
  deciderOrganisation: (id: number, reponse: string): Promise<Proposition> =>
    appeler("decider_organisation", { id, reponse }),

  /** Tout ce qui a été proposé, accepté ou refusé — la trace qui permet de
   *  défaire (`intra-decision-conservee`). */
  historiqueOrganisation: (projetId: number): Promise<Proposition[]> =>
    appeler("historique_organisation", { projetId }),
};

// Documents › Notes. Écrire une note marche partout (même hors connexion : le
// geste est gardé puis rejoué) ; l'échanger avec `.solo/notes/` demande la
// machine — depuis un appareil, c'est proposé (Historique › File d'attente).
export const notesApi = {
  lister: (projetId: number): Promise<NoteProjet[]> => appeler("lister_notes", { projetId }),

  obtenir: (projetId: number, code: string): Promise<NoteProjet> =>
    appeler("obtenir_note", { projetId, code }),

  /** Sans `code` : une nouvelle note, dont le code naît du titre. */
  enregistrer: (projetId: number, code: string | null, titre: string, corps: string): Promise<NoteProjet> =>
    apresIngestion(
      projetId,
      appeler("enregistrer_note", { projetId, code, titre, corps }, {
        action: `Enregistrer la note « ${titre || "sans titre"} »`,
        projetId,
      }),
    ),

  synchroniser: (projetId: number): Promise<RapportNotes> =>
    apresIngestion(
      projetId,
      appeler("synchroniser_notes", { projetId }, { action: "Synchroniser les notes avec le projet", projetId }),
    ),

  /** Un conflit : garder la version de Solo (le fichier est réécrit) ou celle
   *  du projet (Solo relit le fichier). */
  trancher: (projetId: number, code: string, garder: "solo" | "projet"): Promise<NoteProjet> =>
    apresIngestion(
      projetId,
      appeler("trancher_note", { projetId, code, garder }, {
        action: `Garder la version ${garder === "solo" ? "de Solo" : "du projet"} de la note « ${code} »`,
        projetId,
      }),
    ),

  /** Retire la note de Solo **et** son fichier du projet. */
  supprimer: (projetId: number, code: string): Promise<boolean> =>
    apresIngestion(
      projetId,
      appeler("supprimer_note", { projetId, code }, { action: `Supprimer la note « ${code} »`, projetId }),
    ),

  /** Le parseur de l'ingestion, pour l'aperçu : un résultat par texte. */
  analyser: (textes: string[]): Promise<NoeudApercu[][]> =>
    appeler("analyser_connaissance", { textes }, undefined, "echouer"),
};

// `[[code]]` : ce que chaque code du projet désigne.
export const mentionsApi = {
  cibles: (projetId: number): Promise<CibleMention[]> => appeler("cibles_mentions", { projetId }),
};

// Le sceau : un secret saisi sur un appareil voyage **chiffré pour la machine**
// (`src/lib/sceau.ts`, `crates/solo-core/src/vault/sceau.rs`). La clé publique
// est gardée sur l'appareil — elle n'est pas un secret, et permet de sceller
// hors connexion.
const CLE_SCEAU = "solo-cle-sceau";

async function clePubliqueMachine(): Promise<string> {
  try {
    const cle = await appeler<string>("cle_sceau", {}, undefined, "echouer");
    localStorage.setItem(CLE_SCEAU, cle);
    return cle;
  } catch (e) {
    const gardee = localStorage.getItem(CLE_SCEAU);
    if (gardee) return gardee;
    throw e;
  }
}

export const sceauApi = {
  /** Range un secret au coffre de la machine depuis un appareil : scellé ici,
   *  proposé en file, ouvert seulement par la machine après confirmation. La
   *  valeur en clair ne quitte pas cette fonction. */
  // SECURITY: seul le sceau entre en file (et dans la file locale hors
  // connexion) ; `sceller` ne garde rien.
  definir: async (projetId: number, cle: string, valeur: string, libelle: string | null, geste: Geste): Promise<void> => {
    const { sceller, contexteSceau } = await import("./sceau");
    const scelle = sceller(await clePubliqueMachine(), valeur, contexteSceau(projetId, cle));
    await appeler("definir_secret_scelle", { projetId, cle, libelle, scelle }, geste);
  },
};

/** Un accès décrit par la personne (aucune valeur secrète : `secrets` nomme des
 *  clés du coffre). */
export interface AccesNouveau {
  code?: string;
  nom: string;
  genre: string;
  environnement?: string;
  adresse?: string;
  champs: Record<string, string>;
  secrets: string[];
  description?: string;
}

export const accesApi = {
  /** Ajoute un bloc `::: acces` à `.solo/acces.md`, puis le relit. Rend le
   *  code reçu. Depuis un appareil : proposé à la machine. */
  ajouter: (projetId: number, acces: AccesNouveau): Promise<string> =>
    apresIngestion(
      projetId,
      appeler("ajouter_acces", { projetId, acces }, { action: `Ajouter l'accès « ${acces.nom} »`, projetId }),
    ),
};

export const relaisApi = {
  /** Ouvre (ou retrouve) le relais d'un accès local de la machine
   *  (`http://dev.test`, `http://localhost:8000`) sur le tunnel Tailscale, et
   *  rend son lien signé. Refusé si l'accès n'est pas local ou si la porte est
   *  fermée. */
  ouvrir: (projetId: number, acces: string): Promise<string> =>
    appeler("ouvrir_relais", { projetId, acces }),
};

/** Le lien de téléchargement de l'exécutable d'un accès (`build:` dans
 *  `.solo/acces.md`). */
export interface LienBuild {
  lien: string;
  nom: string;
  version: string | null;
  taille: number;
}

export const buildApi = {
  /** Un lien signé, valable 15 minutes, sur le tunnel Tailscale : ce que le
   *  téléphone télécharge. Refusé si la porte est fermée ou si le fichier
   *  n'a pas encore été construit. */
  lien: (projetId: number, acces: string): Promise<LienBuild> =>
    appeler("lien_build", { projetId, acces }),
  /** Lance l'exécutable sur la machine (un APK y est montré dans son dossier). */
  lancer: (projetId: number, acces: string): Promise<{ nom: string; version: string | null }> =>
    appeler("lancer_build", { projetId, acces }),
};

/** Ouvre une adresse web hors de Solo : dans l'app du téléphone, par le
 *  navigateur du système (la vue web n'ouvre pas d'autre fenêtre) ; ailleurs,
 *  dans un nouvel onglet. */
export async function ouvrirExterne(url: string): Promise<void> {
  if (dansLAppMobile()) {
    await invoke("plugin:opener|open_url", { url });
    return;
  }
  window.open(url, "_blank", "noopener");
}

export const ficheApi = {
  /** Réécrit `.solo/fiche.md` — seulement si le fichier est encore `base`, le
   *  texte d'où la modification est partie. Depuis un appareil : proposé. */
  ecrire: (projetId: number, texte: string, base: string): Promise<number> =>
    apresIngestion(
      projetId,
      appeler("ecrire_fiche", { projetId, texte, base }, { action: "Modifier la fiche du projet", projetId }),
    ),
};

/** Une étape de script, telle que la décrit le formulaire de Lancement. */
export interface CommandeNouvelle {
  label: string;
  cmd: string;
  auto: boolean;
  cwd?: string;
  check?: string;
  attendu?: string;
}

export interface ScriptNouveau {
  /** Le nom du fichier `.solo/script/<nom>.md`. */
  nom: string;
  commandes: CommandeNouvelle[];
  description?: string;
}

export const scriptApi = {
  /** Crée la séquence, ou ajoute les étapes au bout si elle existe, puis la
   *  relit. Rend le nombre d'étapes ajoutées. Depuis un appareil : proposé. */
  ajouter: (projetId: number, script: ScriptNouveau): Promise<number> =>
    apresIngestion(
      projetId,
      appeler("ajouter_script", { projetId, script }, { action: `Ajouter au script « ${script.nom} »`, projetId }),
    ),
};

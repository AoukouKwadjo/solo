import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  Copy,
  Eye,
  EyeOff,
  KeyRound,
  Lock,
  Monitor,
  Pencil,
  Plus,
  ShieldCheck,
  Smartphone,
  Trash2,
  X,
} from "lucide-react";

import { Badge, Button, TextInput } from "../../components/ui";
import { coffreAppareilApi, connaissanceApi, sceauApi, vaultApi } from "../../lib/bridge-api";
import { lectureDisponible, lireAuTelephone } from "../../lib/coffre-appareil";
import { surMachine } from "../../lib/mode-client";
import { useRevision } from "../../stores/connaissance";
import { useIdentifiantsStore } from "../../stores/identifiants";
import { useNotificationsStore } from "../../stores/notifications";
import type { ElementConnaissance, SecretMeta } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import { BoutonSynchroniser } from "../project-detail/Synchroniser";
import { lireAcces, usagesDe, type Acces } from "./acces";
import { COULEUR, IconeAcces } from "./IconeAcces";
import { FormulaireAcces } from "./FormulaireAcces";

/** Une ligne de l'écran : une clé, qu'elle soit déjà au coffre ou seulement
 *  réclamée par un accès. */
interface Ligne {
  cle: string;
  meta: SecretMeta | null;
}

/** Projet › Identifiants — les clés, mots de passe et variables du projet,
 *  rangés **par accès** (la base de prod, l'API, le SSH…), puis le reste.
 *
 *  ```
 *  ┌ ☁ Base de production ───────────────────────────────────┐
 *  │ DB_PASSWORD  Mot de passe prod   ••••••••   👁 ⧉ ✎ 🗑   │
 *  │ DB_USER      — manquant —                     [Renseigner] │
 *  ├ Autres clés et variables ────────────────────────────────┤
 *  │ STRIPE_KEY   Clé API Stripe      ••••••••   👁 ⧉ ✎ 🗑   │
 *  └──────────────────────────────────────────────────────────┘
 *  ```
 *
 *  Tout s'affiche en lecture ; le **crayon** rend la ligne modifiable et dit,
 *  avant d'enregistrer, ce que la modification touche (les accès qui utilisent
 *  la clé) et jusqu'où elle porte (ce projet, cette machine). Les valeurs ne
 *  sont jamais gardées par l'écran : elles sont demandées au coffre à la volée,
 *  et oubliées en quittant l'onglet. */
export function IdentifiantsProjet({ projetId }: { projetId: number }) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const vise = useIdentifiantsStore((s) => s.vise);
  const oublierVise = useIdentifiantsStore((s) => s.oublier);
  const [secrets, setSecrets] = useState<SecretMeta[] | null>(null);
  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [edition, setEdition] = useState<string | null>(null);
  const [nouvelle, setNouvelle] = useState(false);
  const [nouvelAcces, setNouvelAcces] = useState(false);
  const [surbrillance, setSurbrillance] = useState<string | null>(null);
  // Au téléphone, le coffre se lit à la demande, scellé pour l'app et après
  // l'empreinte (`security.md` n° 4) ; la liste ne porte que des noms.
  const machine = surMachine();

  const chargerSecrets = useCallback(() => {
    if (!machine) {
      coffreAppareilApi
        .cles(projetId)
        .then((r) =>
          setSecrets(
            r.cles.map((c, i) => ({
              id: -1 - i,
              projet_id: projetId,
              cle: c.cle,
              libelle: c.libelle,
              maj_le: "",
              machine_seulement: !c.lisible,
            })),
          ),
        )
        // Hors de la porte Tailscale (le client web ouvert sur la machine),
        // la liste vient du coffre lui-même — des noms, jamais des valeurs.
        .catch(() =>
          vaultApi
            .lister(projetId)
            .then(setSecrets)
            .catch(() => setSecrets([])),
        );
      return;
    }
    vaultApi
      .lister(projetId)
      .then(setSecrets)
      .catch((e) => {
        setSecrets([]);
        notifier(String(e), "erreur");
      });
  }, [projetId, notifier, machine]);
  useEffect(() => chargerSecrets(), [chargerSecrets]);

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  const acces = useMemo(() => lireAcces(construireArbre(elements)), [elements]);

  // Une clé visée depuis Lancement : mise en évidence une fois, puis oubliée.
  useEffect(() => {
    if (!vise || secrets === null) return;
    const [id, ...reste] = vise.split(":");
    if (Number(id) !== projetId) return;
    const cle = reste.join(":");
    setSurbrillance(cle);
    oublierVise();
    const t = window.setTimeout(() => setSurbrillance(null), 2500);
    return () => window.clearTimeout(t);
  }, [vise, secrets, projetId, oublierVise]);

  const parCle = useMemo(() => new Map((secrets ?? []).map((s) => [s.cle, s])), [secrets]);
  const groupes = useMemo(
    () =>
      acces
        .filter((a) => a.secrets.length > 0)
        .map((a) => ({
          acces: a,
          lignes: a.secrets.map((cle): Ligne => ({ cle, meta: parCle.get(cle) ?? null })),
        })),
    [acces, parCle],
  );
  const reclamees = new Set(acces.flatMap((a) => a.secrets));
  const autres: Ligne[] = (secrets ?? [])
    .filter((s) => !reclamees.has(s.cle))
    .map((s) => ({ cle: s.cle, meta: s }));
  const manquantes = [...reclamees].filter((c) => !parCle.has(c)).length;

  const commun = {
    projetId,
    acces,
    edition,
    surbrillance,
    machine,
    onEditer: (cle: string | null) => setEdition(cle),
    onChange: chargerSecrets,
  };

  return (
    <div className="h-full space-y-4 overflow-y-auto bg-surface p-6">
      <section className="border border-bord bg-surface2 p-4">
        <div className="flex flex-wrap items-center gap-3">
          <ShieldCheck className="h-6 w-6 shrink-0 text-emerald-500" />
          <div className="min-w-0 flex-1 max-md:min-w-[calc(100%-2.5rem)]">
            <h2 className="text-base font-bold text-fg">Identifiants</h2>
            <p className="text-xs text-muted">
              Mots de passe, clés d'API, variables d'environnement — rangés par accès.
            </p>
          </div>
          {secrets !== null && (
            <span className="flex flex-wrap gap-1.5">
              <Badge color="gray">{secrets.length} au coffre</Badge>
              {manquantes > 0 && <Badge color="warning">{manquantes} manquante{manquantes > 1 ? "s" : ""}</Badge>}
            </span>
          )}
          <BoutonSynchroniser
            projetId={projetId}
            portee={["acces", "secrets"]}
            titre="Relit .solo/acces.md, et range au coffre les valeurs écrites dans .solo/secrets.md"
          />
          <Button color="light" size="sm" onClick={() => setNouvelAcces(true)}>
            <Plus className="mr-1.5 h-4 w-4" />
            Nouvel accès
          </Button>
          {machine && (
            <Button color="indigo" size="sm" onClick={() => setNouvelle(true)}>
              <Plus className="mr-1.5 h-4 w-4" />
              Ajouter
            </Button>
          )}
        </div>
        <p className="mt-3 inline-flex items-start gap-1.5 text-xs text-muted">
          <Lock className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          {machine
            ? "Chiffré AES-256-GCM, clé maître dans le keyring du système. Le coffre ne se synchronise pas ; un téléphone jumelé lit une valeur à sa demande, scellée pour lui et après son empreinte — sauf les clés gardées sur la machine (icône écran)."
            : lectureDisponible()
              ? "Le coffre reste sur ta machine. Une valeur arrive à ta demande, scellée pour ce téléphone, et s'affiche après ton empreinte ou ton code (valable 5 minutes)."
              : "Le coffre reste sur ta machine. Les valeurs s'affichent dans l'app Solo du téléphone, après ton empreinte."}
        </p>
      </section>

      {nouvelAcces && (
        <FormulaireAcces
          projetId={projetId}
          onFin={(cree) => {
            setNouvelAcces(false);
            if (cree) chargerSecrets();
          }}
        />
      )}

      {nouvelle && (
        <FormulaireNouvelle
          projetId={projetId}
          acces={acces}
          existantes={parCle}
          onFin={(cree) => {
            setNouvelle(false);
            if (cree) chargerSecrets();
          }}
        />
      )}

      {secrets === null ? (
        <p className="text-sm text-muted">Chargement…</p>
      ) : (
        <>
          {groupes.map(({ acces: a, lignes }) => (
            <Groupe
              key={a.code}
              titre={a.nom}
              sousTitre={[a.environnement, a.adresse].filter(Boolean).join(" · ")}
              icone={
                <span
                  className="arrondi flex h-8 w-8 items-center justify-center rounded-lg text-white"
                  style={{ background: COULEUR[a.genre] }}
                >
                  <IconeAcces acces={a} className="h-4 w-4" />
                </span>
              }
            >
              {lignes.map((l) => (
                <LigneIdentifiant key={l.cle} ligne={l} {...commun} />
              ))}
            </Groupe>
          ))}

          <Groupe
            titre="Autres clés et variables"
            sousTitre="Au coffre, sans accès qui les cite"
            icone={
              <span className="arrondi flex h-8 w-8 items-center justify-center rounded-lg bg-fg/10 text-muted">
                <KeyRound className="h-4 w-4" />
              </span>
            }
          >
            {!machine ? (
              <p className="px-3 py-3 text-xs text-muted">
                Les clés rangées au coffre sans accès qui les cite ne se listent que devant ta machine.
              </p>
            ) : autres.length === 0 ? (
              <p className="px-3 py-3 text-xs text-muted">
                {secrets.length === 0 && groupes.length === 0
                  ? "Aucun identifiant. « Ajouter », ou écris-les dans .solo/secrets.md (/solo-secrets) puis « Synchroniser » : les valeurs passent au coffre et le fichier n'en garde que la référence."
                  : "Toutes les clés du coffre sont citées par un accès."}
              </p>
            ) : (
              autres.map((l) => <LigneIdentifiant key={l.cle} ligne={l} {...commun} />)
            )}
          </Groupe>
        </>
      )}
    </div>
  );
}

/** Au téléphone : une nouvelle valeur, **scellée** pour la machine puis
 *  proposée. L'ancienne n'est jamais lue ici. */
function RemplacerScelle({ projetId, cle, onFin }: { projetId: number; cle: string; onFin: () => void }) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [valeur, setValeur] = useState("");
  const [enCours, setEnCours] = useState(false);
  const proposer = () => {
    setEnCours(true);
    sceauApi
      .definir(projetId, cle, valeur, null, { action: `Remplacer ${cle} au coffre`, projetId })
      .then(() => notifier(`« ${cle} » rangé au coffre.`, "succes"))
      // « Proposé à ta machine » : le cas attendu, un message passager.
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => {
        setValeur("");
        setEnCours(false);
        onFin();
      });
  };
  return (
    <div className="mt-2 flex flex-wrap items-center gap-2 border-t border-bord pt-2">
      <TextInput
        className="min-w-[10rem] flex-1"
        type="password"
        autoComplete="new-password"
        value={valeur}
        onChange={(e) => setValeur(e.target.value)}
        placeholder="nouvelle valeur"
        autoFocus
      />
      <Button color="indigo" size="xs" disabled={enCours || valeur === ""} onClick={proposer}>
        Proposer à ma machine
      </Button>
      <p className="w-full text-[11px] text-muted">
        Chiffrée pour ta machine avant de partir ; l'ancienne valeur y sera remplacée quand tu confirmeras.
      </p>
    </div>
  );
}

function Groupe({
  titre,
  sousTitre,
  icone,
  children,
}: {
  titre: string;
  sousTitre?: string;
  icone: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="border border-bord bg-surface">
      <header className="flex items-center gap-3 border-b border-bord px-3 py-2">
        {icone}
        <div className="min-w-0">
          <h3 className="truncate text-sm font-semibold text-fg">{titre}</h3>
          {sousTitre && <p className="truncate text-[11px] text-muted">{sousTitre}</p>}
        </div>
      </header>
      <ul className="divide-y divide-bord">{children}</ul>
    </section>
  );
}

interface PropsLigne {
  projetId: number;
  ligne: Ligne;
  acces: Acces[];
  edition: string | null;
  surbrillance: string | null;
  machine: boolean;
  onEditer: (cle: string | null) => void;
  onChange: () => void;
}

function LigneIdentifiant({ projetId, ligne, acces, edition, surbrillance, machine, onEditer, onChange }: PropsLigne) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [revele, setRevele] = useState<string | null>(null);
  const ref = useRef<HTMLLIElement>(null);
  const { cle, meta } = ligne;
  const enEdition = edition === cle;
  const visee = surbrillance === cle;

  useEffect(() => {
    if (visee) ref.current?.scrollIntoView({ block: "center", behavior: "smooth" });
  }, [visee]);

  // Au téléphone : la valeur arrive scellée et s'ouvre après l'empreinte.
  const obtenir = (): Promise<string> => (machine ? vaultApi.obtenir(projetId, cle) : lireAuTelephone(projetId, cle));

  // Une valeur montrée au téléphone se masque d'elle-même.
  useEffect(() => {
    if (machine || revele === null) return;
    const t = window.setTimeout(() => setRevele(null), 30_000);
    return () => window.clearTimeout(t);
  }, [machine, revele]);

  const basculer = () => {
    if (revele !== null) {
      setRevele(null);
      return;
    }
    obtenir()
      .then(setRevele)
      .catch((e) => notifier(String(e), "erreur"));
  };

  const copier = () =>
    obtenir()
      .then((v) => navigator.clipboard.writeText(v))
      .then(() => {
        notifier(`Valeur de « ${cle} » copiée.`, "succes");
        // Au téléphone, le presse-papiers est vidé après 30 s (si le
        // navigateur le permet encore à ce moment-là).
        if (!machine) window.setTimeout(() => void navigator.clipboard.writeText("").catch(() => {}), 30_000);
      })
      .catch((e) => notifier(String(e), "erreur"));

  const basculerPortee = () => {
    if (!meta) return;
    vaultApi
      .definirPortee(projetId, cle, !meta.machine_seulement)
      .then(() => {
        notifier(
          meta.machine_seulement
            ? `« ${cle} » se lit au téléphone, après l'empreinte.`
            : `« ${cle} » reste sur la machine.`,
          "succes",
        );
        onChange();
      })
      .catch((e) => notifier(String(e), "erreur"));
  };

  const lisibleIci = !machine && meta !== null && !meta.machine_seulement;

  const supprimer = () => {
    const touches = usagesDe(cle, acces).map((a) => a.nom);
    const suite = touches.length > 0 ? `\n\nAccès qui ne pourront plus l'utiliser : ${touches.join(", ")}.` : "";
    if (!window.confirm(`Supprimer « ${cle} » du coffre ? La valeur ne se récupère pas.${suite}`)) return;
    vaultApi
      .supprimer(projetId, cle)
      .then(() => {
        notifier(`« ${cle} » supprimé du coffre.`, "succes");
        onChange();
      })
      .catch((e) => notifier(String(e), "erreur"));
  };

  const bouton = "flex h-7 w-7 items-center justify-center rounded text-muted transition hover:bg-fg/10 hover:text-fg";

  return (
    <li
      ref={ref}
      className={`px-3 py-2 transition-colors ${visee ? "bg-indigo-500/10 ring-2 ring-indigo-400 ring-inset" : ""}`}
    >
      <div className="flex flex-wrap items-center gap-2">
        <KeyRound className={`h-4 w-4 shrink-0 ${meta ? "text-amber-500" : "text-muted"}`} />
        <div className="min-w-0 flex-1 max-md:min-w-[calc(100%-1.5rem)]">
          <p className="truncate font-mono text-sm font-semibold text-fg">{cle}</p>
          <p className="truncate text-xs text-muted">
            {!meta
              ? "réclamée par un accès, absente du coffre"
              : !machine && meta.machine_seulement
                ? "gardée sur la machine"
                : !machine && !lectureDisponible()
                  ? "s'affiche dans l'app Solo du téléphone"
                  : meta.libelle || (machine ? "sans libellé" : "s'affiche après ton empreinte")}
          </p>
        </div>
        {!machine ? (
          <>
            {lisibleIci && lectureDisponible() && (
              <>
                <code
                  className={`max-w-[14rem] truncate rounded bg-fg/5 px-2 py-0.5 text-xs text-fg ${revele === null ? "tracking-widest" : ""}`}
                >
                  {revele ?? "••••••••"}
                </code>
                <button type="button" onClick={basculer} title={revele !== null ? "Masquer" : "Afficher"} className={bouton}>
                  {revele !== null ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
                <button type="button" onClick={() => void copier()} title="Copier la valeur" className={bouton}>
                  <Copy className="h-4 w-4" />
                </button>
              </>
            )}
            <Button color="light" size="xs" onClick={() => onEditer(enEdition ? null : cle)}>
              <Pencil className="mr-1 h-3.5 w-3.5" />
              Remplacer
            </Button>
          </>
        ) : meta ? (
          <>
            <code
              className={`max-w-[14rem] truncate rounded bg-fg/5 px-2 py-0.5 text-xs text-fg ${revele === null ? "tracking-widest" : ""}`}
            >
              {revele ?? "••••••••"}
            </code>
            <button type="button" onClick={basculer} title={revele !== null ? "Masquer" : "Afficher"} className={bouton}>
              {revele !== null ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
            </button>
            <button type="button" onClick={() => void copier()} title="Copier la valeur" className={bouton}>
              <Copy className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={basculerPortee}
              title={
                meta.machine_seulement
                  ? "Gardée sur la machine : un téléphone jumelé ne la lit pas. Cliquer pour la rendre lisible."
                  : "Lisible au téléphone, scellée pour lui et après son empreinte. Cliquer pour la garder sur la machine."
              }
              aria-pressed={!meta.machine_seulement}
              className={`${bouton} ${meta.machine_seulement ? "" : "text-indigo-600"}`}
            >
              {meta.machine_seulement ? <Monitor className="h-4 w-4" /> : <Smartphone className="h-4 w-4" />}
            </button>
            <button
              type="button"
              onClick={() => onEditer(enEdition ? null : cle)}
              title="Modifier"
              aria-pressed={enEdition}
              className={`${bouton} ${enEdition ? "bg-indigo-500/15 text-indigo-600" : ""}`}
            >
              <Pencil className="h-3.5 w-3.5" />
            </button>
            <button type="button" onClick={supprimer} title="Supprimer" className={`${bouton} hover:text-rose-500`}>
              <Trash2 className="h-4 w-4" />
            </button>
          </>
        ) : (
          <Button color="warning" size="xs" onClick={() => onEditer(enEdition ? null : cle)}>
            <Pencil className="mr-1 h-3.5 w-3.5" />
            Renseigner
          </Button>
        )}
      </div>

      {enEdition && !machine && <RemplacerScelle projetId={projetId} cle={cle} onFin={() => onEditer(null)} />}
      {enEdition && machine && (
        <Edition
          projetId={projetId}
          cle={cle}
          meta={meta}
          acces={acces}
          onFin={(fait) => {
            onEditer(null);
            setRevele(null);
            if (fait) onChange();
          }}
        />
      )}
    </li>
  );
}

/** Ce qu'une modification touche, dit **avant** d'enregistrer. */
function Consequences({ cle, acces, nouvelleCle }: { cle: string; acces: Acces[]; nouvelleCle: boolean }) {
  const touches = usagesDe(cle, acces);
  return (
    <div className="space-y-1.5 border-l-2 border-amber-400 bg-amber-500/5 px-3 py-2 text-xs text-fg">
      <p className="flex items-center gap-1.5 font-semibold">
        <AlertTriangle className="h-3.5 w-3.5 text-amber-500" />
        Ce que ça change
      </p>
      <ul className="list-disc space-y-0.5 pl-5 text-muted">
        <li>
          <strong className="text-fg">Portée</strong> : ce projet seulement, et le coffre de cette
          machine seulement — il ne se synchronise vers aucun autre appareil.
        </li>
        {touches.length > 0 ? (
          <li>
            <strong className="text-fg">Accès concernés</strong> : {touches.map((a) => a.nom).join(", ")}.
            Ils liront la nouvelle valeur à leur prochaine utilisation.
          </li>
        ) : (
          <li>Aucun accès déclaré ne cite cette clé.</li>
        )}
        {!nouvelleCle && (
          <li>
            <strong className="text-fg">L'ancienne valeur est remplacée</strong> et ne se récupère
            pas. Ce qui l'a déjà lue — un serveur lancé, un <code>.env</code> généré — la garde
            jusqu'à sa relance.
          </li>
        )}
        <li>
          <code>.solo/secrets.md</code> n'est pas réécrit : il ne garde que la référence, jamais la
          valeur.
        </li>
      </ul>
    </div>
  );
}

function Edition({
  projetId,
  cle,
  meta,
  acces,
  onFin,
}: {
  projetId: number;
  cle: string;
  meta: SecretMeta | null;
  acces: Acces[];
  onFin: (fait: boolean) => void;
}) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [libelle, setLibelle] = useState(meta?.libelle ?? "");
  const [valeur, setValeur] = useState("");
  const [voir, setVoir] = useState(false);
  const [enCours, setEnCours] = useState(false);
  const libelleChange = (meta?.libelle ?? "") !== libelle.trim();
  const rien = valeur === "" && !libelleChange;

  const enregistrer = async () => {
    if (meta === null && valeur === "") {
      notifier("Une clé absente du coffre a besoin d'une valeur.", "info");
      return;
    }
    setEnCours(true);
    try {
      // Libellé seul : le coffre n'a qu'une écriture (clé, valeur, libellé) — la
      // valeur actuelle est relue puis réécrite telle quelle.
      const v = valeur !== "" ? valeur : await vaultApi.obtenir(projetId, cle);
      await vaultApi.definir(projetId, cle, v, libelle.trim() || null);
      notifier(`« ${cle} » ${meta ? "mis à jour" : "rangé au coffre"}.`, "succes");
      onFin(true);
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setEnCours(false);
    }
  };

  return (
    <div className="mt-2 space-y-2">
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
        <label className="space-y-1 text-xs text-muted">
          Libellé
          <TextInput value={libelle} placeholder="Mot de passe BD prod" onChange={(e) => setLibelle(e.target.value)} />
        </label>
        <label className="space-y-1 text-xs text-muted">
          {meta ? "Nouvelle valeur (vide : inchangée)" : "Valeur"}
          <span className="flex gap-1">
            <TextInput
              className="flex-1"
              type={voir ? "text" : "password"}
              value={valeur}
              autoComplete="off"
              autoFocus
              onChange={(e) => setValeur(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !rien) void enregistrer();
                if (e.key === "Escape") onFin(false);
              }}
            />
            <button
              type="button"
              onClick={() => setVoir((x) => !x)}
              title={voir ? "Masquer la saisie" : "Afficher la saisie"}
              className="flex w-9 items-center justify-center border border-bord text-muted hover:text-fg"
            >
              {voir ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
            </button>
          </span>
        </label>
      </div>
      <Consequences cle={cle} acces={acces} nouvelleCle={meta === null} />
      <div className="flex justify-end gap-2">
        <Button color="light" size="xs" onClick={() => onFin(false)}>
          <X className="mr-1 h-3.5 w-3.5" />
          Annuler
        </Button>
        <Button color="indigo" size="xs" disabled={enCours || rien} onClick={() => void enregistrer()}>
          <Check className="mr-1 h-3.5 w-3.5" />
          {enCours ? "Chiffrement…" : "Enregistrer"}
        </Button>
      </div>
    </div>
  );
}

function FormulaireNouvelle({
  projetId,
  acces,
  existantes,
  onFin,
}: {
  projetId: number;
  acces: Acces[];
  existantes: Map<string, SecretMeta>;
  onFin: (cree: boolean) => void;
}) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [cle, setCle] = useState("");
  const [libelle, setLibelle] = useState("");
  const [valeur, setValeur] = useState("");
  const [enCours, setEnCours] = useState(false);
  const c = cle.trim();
  const existe = existantes.has(c);

  const ajouter = async () => {
    if (c === "" || valeur === "") {
      notifier("Renseigne au moins la clé et la valeur.", "info");
      return;
    }
    setEnCours(true);
    try {
      await vaultApi.definir(projetId, c, valeur, libelle.trim() || null);
      notifier(`« ${c} » chiffré et rangé au coffre.`, "succes");
      onFin(true);
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setEnCours(false);
    }
  };

  return (
    <section className="space-y-2 border border-indigo-300 bg-surface p-3">
      <h3 className="text-sm font-semibold text-fg">Nouvelle clé</h3>
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
        <label className="space-y-1 text-xs text-muted">
          Clé
          <TextInput value={cle} placeholder="DB_PASSWORD" autoFocus onChange={(e) => setCle(e.target.value)} />
        </label>
        <label className="space-y-1 text-xs text-muted">
          Libellé (facultatif)
          <TextInput value={libelle} placeholder="Mot de passe BD prod" onChange={(e) => setLibelle(e.target.value)} />
        </label>
        <label className="space-y-1 text-xs text-muted">
          Valeur
          <TextInput
            type="password"
            value={valeur}
            autoComplete="off"
            onChange={(e) => setValeur(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void ajouter();
              if (e.key === "Escape") onFin(false);
            }}
          />
        </label>
      </div>
      {existe && (
        <p className="text-xs text-amber-600">Cette clé existe déjà : enregistrer remplacera sa valeur.</p>
      )}
      {c !== "" && <Consequences cle={c} acces={acces} nouvelleCle={!existe} />}
      <div className="flex justify-end gap-2">
        <Button color="light" size="xs" onClick={() => onFin(false)}>
          Annuler
        </Button>
        <Button color="indigo" size="xs" disabled={enCours} onClick={() => void ajouter()}>
          <Plus className="mr-1 h-3.5 w-3.5" />
          {enCours ? "Chiffrement…" : "Ajouter"}
        </Button>
      </div>
    </section>
  );
}

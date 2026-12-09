import { useState } from "react";
import { Copy, Download, ExternalLink, KeyRound, Lock, MousePointerClick, Play, Plus } from "lucide-react";

import { Markdown } from "../../components/Markdown";
import { Badge, Button } from "../../components/ui";
import { DetailPanel } from "../../components/ui/detail-panel";
import { buildApi, ouvrirExterne, relaisApi, runnerApi } from "../../lib/bridge-api";
import { surMachine } from "../../lib/mode-client";
import { useIdentifiantsStore } from "../../stores/identifiants";
import { useNotificationsStore } from "../../stores/notifications";
import { estLocale, estWeb, type Acces } from "./acces";
import { COULEUR, IconeAcces, enLigne } from "./IconeAcces";
import { FormulaireAcces } from "./FormulaireAcces";

interface Props {
  projetId: number;
  acces: Acces[];
  onNaviguer?: (module: string, onglet: string) => void;
}

/** Les accès du projet, sous la bannière de Lancement : une tuile par porte
 *  (le site, l'app mobile, la base locale ou en ligne, l'API…).
 *
 *  ```
 *  4 accès · 2 en ligne · 1 local · 3 identifiants
 *  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐
 *  │ 🌐 Site  │ │ 📱 App   │ │ ☁ BD     │ │ 🗄 BD    │   clic : ouvrir / copier
 *  │ prod     │ │ Android  │ │ prod     │ │ local    │   clic droit : le détail
 *  └──────────┘ └──────────┘ └──────────┘ └──────────┘
 *  ```
 *
 *  Le détail (clic droit, ou appui long au téléphone) montre ce qu'il faut pour
 *  entrer ; les identifiants y sont **floutés** — on ne les lit pas ici, un clic
 *  mène à Projet › Identifiants, sur la bonne clé. */
export function BandeAcces({ projetId, acces, onNaviguer }: Props) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const viser = useIdentifiantsStore((s) => s.viser);
  const [detail, setDetail] = useState<Acces | null>(null);
  const [ajout, setAjout] = useState(false);

  const copier = (texte: string, quoi: string) =>
    void navigator.clipboard
      .writeText(texte)
      .then(() => notifier(`${quoi} copié.`, "succes"))
      .catch(() => notifier("Copie impossible ici.", "erreur"));

  // L'exécutable d'un accès : un fichier construit sur la machine (lancé là,
  // téléchargé au téléphone par le tunnel), ou une adresse externe — release
  // git, page de store, lien direct — ouverte là où l'on est.
  const ouvrirBuild = (a: Acces) => {
    const erreur = (e: unknown) => notifier(String(e), "erreur");
    const adresse = estWeb(a.build) ? a.build : "";
    const suivre = () =>
      surMachine() ? runnerApi.ouvrirChemin(adresse).catch(erreur) : ouvrirExterne(adresse).catch(erreur);
    // La machine lance le fichier qu'elle a construit ; s'il n'y est pas, la
    // release publiée fait l'affaire.
    if (surMachine() && lanceSurMachine(a)) {
      buildApi
        .lancer(projetId, a.code)
        .then((r) => notifier(`${r.nom} lancé.`, "succes"))
        .catch((e) => (adresse ? suivre() : erreur(e)));
      return;
    }
    // Une adresse (release git, store) reste joignable machine éteinte : le
    // téléphone la suit plutôt que le tunnel.
    if (adresse) {
      suivre();
      return;
    }
    buildApi
      .lien(projetId, a.code)
      .then((r) => ouvrirExterne(r.lien))
      .catch(erreur);
  };

  const ouvrir = (a: Acces) => {
    if (a.build) {
      ouvrirBuild(a);
      return;
    }
    if (!a.adresse) {
      setDetail(a);
      return;
    }
    if (!estWeb(a.adresse)) {
      copier(a.adresse, "Adresse");
      return;
    }
    // Une adresse web s'ouvre là où l'on est : au bureau dans le navigateur de
    // la machine, au téléphone dans le sien.
    if (surMachine()) {
      runnerApi.ouvrirChemin(a.adresse).catch((e) => notifier(String(e), "erreur"));
      return;
    }
    // Au téléphone, `http://dev.test` désignerait le téléphone : l'application
    // de la machine passe par le tunnel, que l'agent relaie pour cet accès.
    if (estLocale(a.adresse)) {
      relaisApi
        .ouvrir(projetId, a.code)
        .then(ouvrirExterne)
        .catch((e) => notifier(String(e), "erreur"));
      return;
    }
    ouvrirExterne(a.adresse).catch((e) => notifier(String(e), "erreur"));
  };

  const versIdentifiant = (cle: string) => {
    viser(projetId, cle);
    setDetail(null);
    onNaviguer?.("projet", "identifiants");
  };

  // Décrire un accès à la main — depuis le téléphone aussi : il est proposé à
  // la machine, les mots de passe scellés pour elle.
  const formulaire = ajout && <FormulaireAcces projetId={projetId} onFin={() => setAjout(false)} />;

  if (acces.length === 0) {
    return (
      <div className="space-y-2">
        {formulaire}
        <div className="flex flex-wrap items-center gap-3 border border-dashed border-bord p-4 text-xs text-muted">
          <span className="min-w-0 flex-1 max-md:basis-full">
            Aucun accès déclaré. Décris-en un ici, ou dans Claude Code lance <code>/solo-acces</code> : il
            décrit dans <code>.solo/acces.md</code> le site, l'app mobile, la base locale ou en ligne,
            l'API… puis « Synchroniser ».
          </span>
          {!ajout && (
            <Button color="indigo" size="xs" onClick={() => setAjout(true)}>
              <Plus className="mr-1 h-3.5 w-3.5" />
              Nouvel accès
            </Button>
          )}
        </div>
      </div>
    );
  }

  const enLigneN = acces.filter(enLigne).length;
  const cles = new Set(acces.flatMap((a) => a.secrets));

  return (
    <div className="space-y-2">
      {formulaire}
      <p className="flex flex-wrap items-center gap-x-3 gap-y-1 px-0.5 text-xs text-muted">
        <span>
          <strong className="text-fg">{acces.length}</strong> accès
        </span>
        <span>
          <strong className="text-fg">{enLigneN}</strong> en ligne
        </span>
        <span>
          <strong className="text-fg">{acces.length - enLigneN}</strong> local
        </span>
        <span>
          <strong className="text-fg">{cles.size}</strong> identifiant{cles.size > 1 ? "s" : ""}
        </span>
        <span className="ml-auto flex items-center gap-1 text-[11px]">
          <MousePointerClick className="h-3.5 w-3.5" />
          clic droit : le détail
        </span>
      </p>

      <div className="grid grid-cols-[repeat(auto-fill,minmax(10.5rem,1fr))] gap-2">
        {acces.map((a) => (
          <button
            key={a.code}
            type="button"
            onClick={() => ouvrir(a)}
            onContextMenu={(e) => {
              e.preventDefault();
              setDetail(a);
            }}
            title={a.adresse || a.nom}
            className="group flex min-w-0 items-center gap-3 border border-bord bg-surface2 p-3 text-left transition hover:border-indigo-400 hover:shadow-sm"
          >
            <span
              className="arrondi flex h-10 w-10 shrink-0 items-center justify-center rounded-xl text-white"
              style={{ background: COULEUR[a.genre] }}
            >
              <IconeAcces acces={a} className="h-5 w-5" />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate text-sm font-semibold text-fg">{a.nom}</span>
              <span className="flex items-center gap-1 text-[11px] text-muted">
                {a.version && <span className="shrink-0 font-medium text-fg/80">{version(a.version)}</span>}
                {a.environnement && <span className="truncate">{a.environnement}</span>}
                {a.secrets.length > 0 && <Lock className="h-3 w-3 shrink-0" />}
              </span>
            </span>
          </button>
        ))}
        {!ajout && (
          <button
            type="button"
            onClick={() => setAjout(true)}
            className="flex min-w-0 items-center justify-center gap-2 border border-dashed border-bord p-3 text-sm text-muted transition hover:border-indigo-400 hover:text-fg"
          >
            <Plus className="h-4 w-4" />
            Nouvel accès
          </button>
        )}
      </div>

      <DetailPanel
        ouvert={detail !== null}
        onFermer={() => setDetail(null)}
        titre={
          detail && (
            <span className="flex items-center gap-2">
              <IconeAcces acces={detail} className="h-4 w-4" />
              {detail.nom}
            </span>
          )
        }
        sousTitre={detail ? [detail.genre, detail.environnement].filter(Boolean).join(" · ") : undefined}
      >
        {detail && (
          <div className="space-y-4 text-sm">
            {detail.adresse && (
              <section className="space-y-1">
                <h5 className="text-[11px] font-semibold tracking-wide text-muted uppercase">Adresse</h5>
                <div className="flex items-center gap-2">
                  <code className="min-w-0 flex-1 bg-surface2 px-2 py-1 text-xs [overflow-wrap:anywhere]">
                    {detail.adresse}
                  </code>
                  <Button color="light" size="xs" onClick={() => copier(detail.adresse, "Adresse")}>
                    <Copy className="h-3.5 w-3.5" />
                  </Button>
                  {estWeb(detail.adresse) && (
                    <Button color="light" size="xs" onClick={() => ouvrir(detail)}>
                      <ExternalLink className="h-3.5 w-3.5" />
                    </Button>
                  )}
                </div>
              </section>
            )}

            {detail.build && (
              <section className="space-y-1">
                <h5 className="text-[11px] font-semibold tracking-wide text-muted uppercase">Build</h5>
                <dl className="divide-y divide-bord border border-bord">
                  {[
                    ["version", detail.version ? version(detail.version) : "non précisée"],
                    ["source", detail.source],
                    [estWeb(detail.build) ? "lien" : "fichier", detail.build],
                    ...(detail.fichier ? [["sur la machine", detail.fichier]] : []),
                  ].map(([cle, valeur]) => (
                    <div key={cle} className="flex items-center gap-3 px-2 py-1.5">
                      <dt className="w-28 shrink-0 text-xs text-muted">{cle}</dt>
                      <dd className="min-w-0 flex-1 text-xs text-fg [overflow-wrap:anywhere]">{valeur}</dd>
                    </div>
                  ))}
                </dl>
                <Button color="indigo" size="xs" onClick={() => ouvrirBuild(detail)}>
                  {surMachine() && lanceSurMachine(detail) ? (
                    <Play className="mr-1 h-3.5 w-3.5" />
                  ) : (
                    <Download className="mr-1 h-3.5 w-3.5" />
                  )}
                  {libelleBuild(detail)}
                </Button>
              </section>
            )}

            {detail.champs.length > 0 && (
              <section className="space-y-1">
                <h5 className="text-[11px] font-semibold tracking-wide text-muted uppercase">Pour entrer</h5>
                <dl className="divide-y divide-bord border border-bord">
                  {detail.champs.map((c) => (
                    <div key={c.cle} className="flex items-center gap-3 px-2 py-1.5">
                      <dt className="w-28 shrink-0 text-xs text-muted">{c.cle}</dt>
                      <dd className="min-w-0 flex-1 text-xs text-fg [overflow-wrap:anywhere]">{c.valeur}</dd>
                      <button
                        type="button"
                        onClick={() => copier(c.valeur, c.cle)}
                        aria-label={`Copier ${c.cle}`}
                        className="rounded p-1 text-muted hover:bg-fg/10 hover:text-fg"
                      >
                        <Copy className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                </dl>
              </section>
            )}

            {detail.secrets.length > 0 && (
              <section className="space-y-1">
                <h5 className="text-[11px] font-semibold tracking-wide text-muted uppercase">Identifiants</h5>
                <ul className="space-y-1.5">
                  {detail.secrets.map((cle) => (
                    <li key={cle}>
                      <button
                        type="button"
                        onClick={() => versIdentifiant(cle)}
                        title="Ouvrir dans Projet › Identifiants"
                        className="flex w-full items-center gap-2 border border-bord px-2 py-1.5 text-left hover:border-indigo-400"
                      >
                        <KeyRound className="h-3.5 w-3.5 shrink-0 text-muted" />
                        <span className="w-32 shrink-0 truncate text-xs font-medium text-fg">{cle}</span>
                        {/* Flouté et factice : la valeur n'est jamais demandée ici. */}
                        <span aria-hidden className="min-w-0 flex-1 truncate text-xs text-fg blur-[3px] select-none">
                          ●●●●●●●●●●●●
                        </span>
                        <Badge color="indigo" size="sm">
                          voir
                        </Badge>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            )}

            {detail.description && (
              <section className="space-y-1">
                <h5 className="text-[11px] font-semibold tracking-wide text-muted uppercase">Notes</h5>
                <Markdown>{detail.description}</Markdown>
              </section>
            )}
          </div>
        )}
      </DetailPanel>
    </div>
  );
}

/** `1.4.2` → `v1.4.2` ; une version déjà préfixée reste telle quelle. */
function version(v: string): string {
  return /^v/i.test(v) ? v : `v${v}`;
}

/** Ce que fait le bouton d'un build, dit avant de le toucher. */
function libelleBuild(a: Acces): string {
  if (surMachine() && lanceSurMachine(a)) return "Lancer";
  return a.source === "store" ? "Ouvrir dans le store" : "Télécharger";
}

/** La machine a-t-elle un fichier à lancer : `fichier`, ou `build` s'il est un
 *  chemin du projet ? */
function lanceSurMachine(a: Acces): boolean {
  return Boolean(a.fichier) || (Boolean(a.build) && !estWeb(a.build));
}

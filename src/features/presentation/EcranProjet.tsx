import { useEffect, useMemo, useState } from "react";
import {
  Brain,
  Eye,
  Folder,
  GitBranch,
  Hammer,
  Square,
  type LucideIcon,
} from "lucide-react";
import {
  Badge,
  ScrollArea,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  Tooltip,
  TooltipProvider,
} from "../../components/ui";
import { presentationApi } from "../../lib/bridge-api";
import { RenduCible } from "./RenduCible";
import { useCompteur } from "./usage";
import { CAPACITES_CLIENT, type Moment, type Squelette } from "./types";
import { TuileErreur } from "../../components/TuileErreur";

// L'écran d'un projet ouvert — le squelette de `intra-trois-niveaux`, rendu.
//
//   modules   → navigation basse
//   pages     → badges sous la barre de titre
//   composants → dans la page
//
// Ce fichier ne décide rien : ni quels modules, ni quelles pages, ni comment
// montrer un sujet. Il **dispose** ce que le cœur a résolu. C'est pour ça qu'il
// est court — et il doit le rester : la première ligne de logique de choix qu'on
// y écrira sera le signe que la décision a fui hors du cœur.

interface Props {
  projetId: number;
}

/**
 * Les icônes de modules, nommées une par une.
 *
 * Tentation évitée : `import * as Icones from "lucide-react"` marche et tire les
 * ~1500 icônes de la bibliothèque dans le bundle principal — mesuré, il passait
 * de 628 kB à 1334 kB. C'est exactement la priorité n° 2 du cadrage prise à
 * l'envers, pour économiser huit lignes.
 *
 * Une icône inconnue rend un carré : le nom vient de la base (`module.icone`),
 * il est **opaque au cœur**, et un nom fantaisiste ne doit pas casser l'écran.
 * Ajouter un module avec une nouvelle icône demande donc une ligne ici — le même
 * contrat que le registre `nom → composant`.
 */
const ICONES: Record<string, LucideIcon> = {
  hammer: Hammer,
  brain: Brain,
  "git-branch": GitBranch,
  folder: Folder,
};

function Icone({ nom, className }: { nom: string; className?: string }) {
  const Trouvee = ICONES[nom] ?? Square;
  return <Trouvee className={className} />;
}

export function EcranProjet({ projetId }: Props) {
  const [squelette, setSquelette] = useState<Squelette | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const [moment, setMoment] = useState<Moment>("coup-d-oeil");
  const [moduleActif, setModuleActif] = useState<string | null>(null);
  const [pageActive, setPageActive] = useState<string | null>(null);

  useEffect(() => {
    let vivant = true;
    setSquelette(null);
    presentationApi
      .squelette(projetId, moment, CAPACITES_CLIENT)
      .then((s) => {
        if (!vivant) return;
        setSquelette(s);
        // Le premier module de la navigation est celui de tête.
        setModuleActif((actuel) =>
          actuel && s.modules.some((m) => m.code === actuel)
            ? actuel
            : (s.modules[0]?.code ?? null),
        );
      })
      .catch((e) => vivant && setErreur(String(e)));
    return () => {
      vivant = false;
    };
  }, [projetId, moment]);

  const module = useMemo(
    () => squelette?.modules.find((m) => m.code === moduleActif) ?? null,
    [squelette, moduleActif],
  );

  // Compter ce qui sert (`intra-observation-usage`). Un module ouvert et gardé
  // plus de quelques secondes est **retenu** ; quitté avant, **abandonné**.
  useCompteur("module", moduleActif, projetId);
  useCompteur("page", pageActive, projetId);

  if (erreur) {
    return (
      <div className="p-6">
        <TuileErreur erreur={erreur} titre="Impossible d'afficher cet écran" />
      </div>
    );
  }

  if (!squelette) {
    return <p className="p-6 text-sm text-muted">Résolution de l'écran…</p>;
  }

  if (squelette.modules.length === 0) {
    return (
      <div className="p-6">
        <p className="text-sm text-fg">Ce projet n'a aucun module organisé.</p>
        <p className="mt-1 text-xs text-muted">
          Son groupe ne déclare rien, et il ne se rabat donc pas sur le socle.
        </p>
      </div>
    );
  }

  return (
    <TooltipProvider delayDuration={400}>
      <div className="flex h-full flex-col bg-surface">
        {/* ── Niveau 2 : les pages, en badges sous la barre de titre ───────── */}
        {module && (
          <Tabs
            key={module.code}
            defaultValue={module.pages[0]?.code}
            onValueChange={(code) => setPageActive(`${module.code}/${code}`)}
            className="flex min-h-0 flex-1 flex-col"
          >
            <div className="flex shrink-0 items-center gap-2 border-b border-bord px-4 py-2">
              <TabsList variante="badge">
                {module.pages.map((page) => (
                  <TabsTrigger key={page.code} value={page.code} variante="badge">
                    {page.titre}
                    {page.reste.length > 0 && (
                      <Badge color="gray" size="sm">
                        +{page.reste.length}
                      </Badge>
                    )}
                  </TabsTrigger>
                ))}
              </TabsList>

              <div className="ml-auto flex items-center gap-2">
                <Tooltip
                  contenu={
                    moment === "coup-d-oeil"
                      ? "Au coup d'œil, l'attention est rare : la forme la moins chère à lire gagne."
                      : "À l'examen, l'attention est disponible : la forme qui en dit le plus gagne."
                  }
                >
                  <button
                    type="button"
                    onClick={() =>
                      setMoment((m) =>
                        m === "coup-d-oeil" ? "examen" : "coup-d-oeil",
                      )
                    }
                    className="inline-flex items-center gap-1 border border-bord px-2 py-1 text-[11px] text-muted transition hover:bg-fg/5 hover:text-fg"
                  >
                    <Eye className="h-3 w-3" />
                    {moment === "coup-d-oeil" ? "coup d'œil" : "examen"}
                  </button>
                </Tooltip>
              </div>
            </div>

            {module.pages.map((page) => (
              <TabsContent
                key={page.code}
                value={page.code}
                className="min-h-0 flex-1 overflow-y-auto"
              >
                {/* ── Niveau 3 : les composants ─────────────────────────────── */}
                <div className="space-y-3 p-4">
                  {/* ── Les invités (`intra-module-invite`) : en tête, parce qu'un
                      signal jugé important par une condition d'état doit être vu
                      avant le contenu résident ────────────────────────────── */}
                  {page.invites.length > 0 && (
                    <div className="space-y-1.5 border-l-2 border-indigo-500 pl-3">
                      <p className="text-[11px] font-semibold tracking-wide text-indigo-500 uppercase">
                        À voir ailleurs
                      </p>
                      {page.invites.map((montre) => (
                        <RenduCible
                          key={`invite-${montre.sujet_code}`}
                          projetId={projetId}
                          montre={montre}
                        />
                      ))}
                    </div>
                  )}

                  {page.composants.map((montre) => (
                    <RenduCible
                      key={montre.sujet_code}
                      projetId={projetId}
                      montre={montre}
                    />
                  ))}

                  {/* ── L'endroit du reste (`intra-place-du-reste`) ──────────── */}
                  {page.reste.length > 0 && (
                    <div className="border-t border-bord pt-3">
                      <p className="mb-2 text-[11px] font-semibold tracking-wide text-muted uppercase">
                        Aussi dans cette page
                      </p>
                      <ScrollArea className="max-h-40">
                        <div className="space-y-1.5 pr-2">
                          {page.reste.map((montre) => (
                            <RenduCible
                              key={montre.sujet_code}
                              projetId={projetId}
                              montre={montre}
                            />
                          ))}
                        </div>
                      </ScrollArea>
                    </div>
                  )}

                  <p className="pt-1 text-[10px] text-muted">
                    charge d'attention : {page.charge}
                    {page.verdict === "previent" && (
                      <span className="ml-1 text-amber-500">
                        · au-delà du premier seuil
                      </span>
                    )}
                  </p>
                </div>
              </TabsContent>
            ))}
          </Tabs>
        )}

        {/* ── Niveau 1 : les modules, en navigation basse ──────────────────── */}
        <nav className="flex shrink-0 items-stretch border-t border-bord bg-surface2">
          {squelette.modules.map((m) => {
            const actif = m.code === moduleActif;
            return (
              <Tooltip key={m.code} contenu={m.probleme}>
                <button
                  type="button"
                  onClick={() => setModuleActif(m.code)}
                  className={`flex flex-1 flex-col items-center gap-0.5 px-3 py-2 text-[11px] transition ${
                    actif
                      ? "bg-fg/10 text-fg"
                      : "text-muted hover:bg-fg/5 hover:text-fg"
                  }`}
                >
                  <Icone nom={m.icone} className="h-4 w-4" />
                  {m.titre}
                </button>
              </Tooltip>
            );
          })}
        </nav>
      </div>
    </TooltipProvider>
  );
}

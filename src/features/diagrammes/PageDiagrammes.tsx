import { lazy, Suspense, useCallback, useEffect, useMemo, useState } from "react";
import { RefreshCw, Shapes } from "lucide-react";

import { Badge, Button, Select } from "../../components/ui";
import { PageDiagramme } from "../../components/PageDiagramme";
import { ChoixMobile } from "../../components/ChoixFeuille";
import { useCompact } from "../../lib/mode-client";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import type { ElementConnaissance } from "../../types";
import { candidats } from "./derivation";
import { versMermaid } from "./mermaid";
import type { TypeDiagramme } from "./modele";
import { useRevision } from "../../stores/connaissance";

const Diagramme = lazy(() =>
  import("../connaissance/composants/Diagramme").then((m) => ({ default: m.Diagramme })),
);

/** Ce que chaque onglet dessine, et la commande qui l'écrit pour de bon. */
const FICHE: Record<TypeDiagramme, { titre: string; commande: string; vide: string }> = {
  "cas-utilisation": {
    titre: "Cas d'utilisation",
    commande: "/solo-cas-utilisation",
    vide: "Aucun workflow à dériver, et aucun fichier `.solo/diagramme/cas-utilisation/`.",
  },
  mct: {
    titre: "Modèle conceptuel de traitement",
    commande: "/solo-mct",
    vide: "Aucune action retenue (How-How) à dériver, et aucun fichier `.solo/diagramme/mct/`.",
  },
  sequence: {
    titre: "Diagrammes de séquence",
    commande: "/solo-sequence",
    vide: "Aucun workflow à dériver, et aucun fichier `.solo/diagramme/sequence/`.",
  },
  mcd: {
    titre: "Modèle conceptuel de données",
    commande: "/solo-mcd",
    vide: "Aucun dictionnaire dans `.solo/db/db.md`, et aucun fichier `.solo/diagramme/mcd/`.",
  },
};

/** Les catégories `.solo/` dont dépend un onglet : ses fichiers dédiés, et ce
 *  dont il se dérive. Synchroniser ne relit que celles-là. */
const CATEGORIES: Record<TypeDiagramme, string[]> = {
  "cas-utilisation": ["diagramme", "idee"],
  mct: ["diagramme", "idee"],
  sequence: ["diagramme", "idee"],
  mcd: ["diagramme", "db"],
};

/** Un onglet du module Diagrammes. Il ne décide pas de ce qu'il montre : la
 *  liste vient de `candidats` (fichiers d'abord, dérivés ensuite) et le dessin
 *  de `versMermaid`. Lui choisit, affiche, et dit d'où vient ce qu'il affiche. */
export function PageDiagrammes({ projetId, type }: { projetId: number; type: TypeDiagramme }) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [elements, setElements] = useState<ElementConnaissance[] | null>(null);
  const [choix, setChoix] = useState("");
  const [sync, setSync] = useState(false);
  const fiche = FICHE[type];

  const compact = useCompact();
  const revision = useRevision(projetId);
  const charger = useCallback(
    () =>
      connaissanceApi
        .lister(projetId)
        .then(setElements)
        .catch((e) => {
          notifier(String(e), "erreur");
          setElements([]);
        }),
    [projetId, notifier, revision],
  );
  useEffect(() => {
    void charger();
  }, [charger]);
  useEffect(() => setChoix(""), [type]);

  const liste = useMemo(() => (elements ? candidats(type, elements) : []), [elements, type]);
  const courant = liste.find((c) => c.cle === choix) ?? liste[0];
  const texte = useMemo(() => (courant ? versMermaid(courant.modele) : ""), [courant]);

  const synchroniser = async () => {
    setSync(true);
    try {
      let n = 0;
      for (const c of CATEGORIES[type]) n += await connaissanceApi.ingererCategorie(projetId, c);
      await connaissanceApi.resoudreRelations(projetId);
      notifier(`${n} fichier(s) synchronisé(s).`, "succes");
      await charger();
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setSync(false);
    }
  };

  const fichiers = liste.filter((c) => c.origine === "fichier");
  const derives = liste.filter((c) => c.origine === "derive");
  const mobile = compact;

  return (
    <div className="h-full min-h-0">
      <PageDiagramme
        titre={
          <span className="flex items-center gap-2">
            <Shapes className="h-5 w-5 shrink-0 text-cyan-600" />
            <span className="truncate">{fiche.titre}</span>
          </span>
        }
        // Mobile : l'origine descend dans la feuille du sélecteur (quand il y a
        // un choix à faire), pour ne pas pousser l'en-tête hors de l'écran.
        badges={
          courant &&
          !(mobile && liste.length > 1) &&
          (courant.origine === "fichier" ? (
            <Badge color="indigo" size="sm" title={courant.source}>
              écrit par {fiche.commande}
            </Badge>
          ) : (
            <Badge
              color="warning"
              size="sm"
              title="Calculé à partir de ce que le projet sait déjà ; aucun fichier dédié."
            >
              dérivé · {courant.source}
            </Badge>
          ))
        }
        filtres={
          liste.length > 1 &&
          (mobile ? (
            <ChoixMobile
              titre={fiche.titre}
              accent="violet"
              defaut={courant?.libelle ?? fiche.titre}
              groupes={[
                {
                  titre: "Décidés",
                  courant: courant?.cle ?? "",
                  options: fichiers.map((c) => ({ valeur: c.cle, libelle: c.libelle })),
                  choisir: setChoix,
                },
                {
                  titre: "Dérivés",
                  courant: courant?.cle ?? "",
                  options: derives.map((c) => ({ valeur: c.cle, libelle: c.libelle })),
                  choisir: setChoix,
                },
              ]}
              pied={
                courant &&
                (courant.origine === "fichier"
                  ? `Écrit par ${fiche.commande} — ${courant.source}`
                  : `Dérivé de ${courant.source} : calculé à partir de ce que le projet sait déjà, aucun fichier dédié.`)
              }
            />
          ) : (
            <Select
              className="w-auto max-w-72"
              sizing="sm"
              value={courant?.cle ?? ""}
              onChange={(e) => setChoix(e.target.value)}
            >
              {fichiers.length > 0 && (
                <optgroup label="Décidés">
                  {fichiers.map((c) => (
                    <option key={c.cle} value={c.cle}>
                      {c.libelle}
                    </option>
                  ))}
                </optgroup>
              )}
              {derives.length > 0 && (
                <optgroup label="Dérivés">
                  {derives.map((c) => (
                    <option key={c.cle} value={c.cle}>
                      {c.libelle}
                    </option>
                  ))}
                </optgroup>
              )}
            </Select>
          ))
        }
        actions={
          <Button color="light" size="sm" onClick={synchroniser} disabled={sync}>
            <RefreshCw className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
            Synchroniser
          </Button>
        }
        description={
          courant?.description ||
          `${fiche.vide} Lance \`${fiche.commande}\` dans Claude Code, puis « Synchroniser ».`
        }
        detail={null}
        onFermerDetail={() => {}}
      >
        {!elements ? (
          <p className="py-8 text-center text-xs text-muted">Chargement…</p>
        ) : courant ? (
          <Suspense
            fallback={<p className="py-8 text-center text-xs text-muted">Chargement du diagramme…</p>}
          >
            <Diagramme corps={texte} />
          </Suspense>
        ) : (
          <div className="flex flex-col items-center gap-2 py-12 text-center">
            <Shapes className="h-10 w-10 text-muted/50" />
            <p className="text-sm font-medium text-fg">Rien à dessiner pour l'instant</p>
            <p className="max-w-md text-xs text-muted">
              Lance <code className="rounded bg-fg/10 px-1">{fiche.commande}</code> dans
              Claude Code, ou <code className="rounded bg-fg/10 px-1">/solo-diagrammes</code>{" "}
              pour les quatre, puis « Synchroniser ».
            </p>
          </div>
        )}
      </PageDiagramme>
    </div>
  );
}

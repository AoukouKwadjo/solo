import { useEffect, useMemo, useState } from "react";
import { Button, Select } from "../../components/ui";
import { RefreshCw, Workflow } from "lucide-react";

import { SurfaceCard } from "../../components/SurfaceCard";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import { RenduElement } from "../connaissance/RenduElement";
import { categorieDe } from "../windows/pages-projet";
import { useRevision } from "../../stores/connaissance";

interface Props {
  projetId: number;
}

function titreScenario(cle: string | null): string {
  if (!cle) return "—";
  return cle.charAt(0).toUpperCase() + cle.slice(1).replace(/[-_]/g, " ");
}

/** Page Tests : pilotée par les éléments `test/<nom>.md` (un scénario = un
 *  fichier). Un sélecteur choisit le scénario ; chaque test décrit son **workflow
 *  complet** via un diagramme en couloirs (swimlane / BPMN). */
export function TestProjet({ projetId }: Props) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [scenario, setScenario] = useState<string>("");
  const [sync, setSync] = useState(false);

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  const tests = useMemo(
    () =>
      construireArbre(elements)
        .filter((n) => categorieDe(n.type_code) === "test")
        .sort((a, b) => (a.cle ?? "").localeCompare(b.cle ?? "")),
    [elements],
  );
  const courant = useMemo(
    () => tests.find((t) => t.cle === scenario) ?? tests[0],
    [tests, scenario],
  );

  const enfants = courant?.enfants ?? [];
  const intro = enfants.filter((e) =>
    ["titre", "analyse", "narratif", "note"].includes(e.type_code),
  );
  const flux = enfants.filter((e) =>
    ["swimlane", "bpmn", "couloirs", "diagramme"].includes(e.type_code),
  );

  const synchroniser = () => {
    setSync(true);
    connaissanceApi
      .ingererCategorie(projetId, "test")
      .then((n) => {
        notifier(`${n} test(s) synchronisé(s).`, "succes");
        return connaissanceApi.lister(projetId);
      })
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setSync(false));
  };

  return (
    <div className="h-full overflow-y-auto bg-surface p-6">
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="flex items-center gap-2 text-2xl font-bold text-fg">
            <Workflow className="h-6 w-6 text-violet-500" />
            Tests
          </h1>
          {tests.length > 0 && (
            <Select sizing="sm" value={courant?.cle ?? ""} onChange={(e) => setScenario(e.target.value)}>
              {tests.map((t) => (
                <option key={t.id} value={t.cle ?? ""}>
                  {titreScenario(t.cle)}
                </option>
              ))}
            </Select>
          )}
        </div>
        <Button color="light" size="sm" onClick={synchroniser} disabled={sync}>
          <RefreshCw className={`mr-1.5 h-4 w-4 ${sync ? "animate-spin" : ""}`} />
          Synchroniser
        </Button>
      </div>

      {!courant ? (
        <SurfaceCard>
          <div className="flex flex-col items-center justify-center gap-2 py-12 text-center">
            <Workflow className="h-10 w-10 text-muted/50" />
            <p className="text-sm font-medium text-fg">Aucun test</p>
            <p className="text-xs text-muted">
              Renseignez <code className="rounded bg-fg/10 px-1">.solo/test/&lt;nom&gt;.md</code>{" "}
              avec un bloc <code className="rounded bg-fg/10 px-1">swimlane</code> (workflow complet)
              puis « Synchroniser ».
            </p>
          </div>
        </SurfaceCard>
      ) : (
        <div className="space-y-4">
          {intro.length > 0 && (
            <SurfaceCard>
              <div className="space-y-2">
                {intro.map((e) => (
                  <RenduElement key={e.id} noeud={e} />
                ))}
              </div>
            </SurfaceCard>
          )}

          {flux.length === 0 ? (
            <SurfaceCard>
              <p className="text-sm text-muted italic">
                Ce test n'a pas de <code className="rounded bg-fg/10 px-1">swimlane</code>.
              </p>
            </SurfaceCard>
          ) : (
            <div className="space-y-4">
              {flux.map((e) => (
                <RenduElement key={e.id} noeud={e} />
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

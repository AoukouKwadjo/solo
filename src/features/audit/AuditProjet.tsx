import { useEffect, useMemo, useState } from "react";
import { Button, Select } from "../../components/ui";
import { CalendarDays, RefreshCw, ShieldCheck } from "lucide-react";

import { SurfaceCard } from "../../components/SurfaceCard";
import { connaissanceApi } from "../../lib/bridge-api";
import { useNotificationsStore } from "../../stores/notifications";
import type { ElementConnaissance } from "../../types";
import { construireArbre } from "../connaissance/arbre";
import { RenduElement } from "../connaissance/RenduElement";
import { useRevision } from "../../stores/connaissance";

interface Props {
  projetId: number;
}

/** Page Audit : pilotée par les éléments `audit/<date>.md` (un audit = un fichier
 *  horodaté). Un sélecteur choisit la date ; chaque audit contient plusieurs
 *  dimensions (sécurité, fiabilité, fonctionnel…) rendues en **treemaps**. */
export function AuditProjet({ projetId }: Props) {
  const notifier = useNotificationsStore((s) => s.notifier);
  const [elements, setElements] = useState<ElementConnaissance[]>([]);
  const [date, setDate] = useState<string>("");
  const [sync, setSync] = useState(false);

  const revision = useRevision(projetId);
  useEffect(() => {
    connaissanceApi
      .lister(projetId)
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"));
  }, [projetId, notifier, revision]);

  // Audits disponibles (un par fichier daté), les plus récents d'abord.
  const audits = useMemo(
    () =>
      construireArbre(elements)
        .filter((n) => n.type_code === "audit")
        .sort((a, b) => (b.cle ?? "").localeCompare(a.cle ?? "")),
    [elements],
  );
  const courante = useMemo(
    () => audits.find((a) => a.cle === date) ?? audits[0],
    [audits, date],
  );

  const enfants = courante?.enfants ?? [];
  const treemaps = enfants.filter((e) => e.type_code === "treemap");
  const intro = enfants.filter((e) =>
    ["titre", "analyse", "narratif", "note"].includes(e.type_code),
  );

  const synchroniser = () => {
    setSync(true);
    connaissanceApi
      .ingererCategorie(projetId, "audit")
      .then((n) => {
        notifier(`${n} audit(s) synchronisé(s).`, "succes");
        return connaissanceApi.lister(projetId);
      })
      .then(setElements)
      .catch((e) => notifier(String(e), "erreur"))
      .finally(() => setSync(false));
  };

  return (
    <div className="h-full overflow-y-auto bg-surface p-6">
      {/* Entête + sélecteur de date (horodatage des audits). */}
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="flex items-center gap-2 text-2xl font-bold text-fg">
            <ShieldCheck className="h-6 w-6 text-emerald-500" />
            Audit
          </h1>
          {audits.length > 0 && (
            <Select sizing="sm" value={courante?.cle ?? ""} onChange={(e) => setDate(e.target.value)}>
              {audits.map((a) => (
                <option key={a.id} value={a.cle ?? ""}>
                  {a.cle ?? "—"}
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

      {!courante ? (
        <SurfaceCard>
          <div className="flex flex-col items-center justify-center gap-2 py-12 text-center">
            <ShieldCheck className="h-10 w-10 text-muted/50" />
            <p className="text-sm font-medium text-fg">Aucun audit</p>
            <p className="text-xs text-muted">
              Renseignez <code className="rounded bg-fg/10 px-1">.solo/audit/&lt;date&gt;.md</code>{" "}
              avec des blocs <code className="rounded bg-fg/10 px-1">treemap</code> (sécurité,
              fiabilité, fonctionnel…) puis « Synchroniser ».
            </p>
          </div>
        </SurfaceCard>
      ) : (
        <div className="space-y-4">
          <p className="inline-flex items-center gap-1.5 text-xs text-muted">
            <CalendarDays className="h-3.5 w-3.5" />
            Audit du {courante.cle}
          </p>

          {intro.length > 0 && (
            <SurfaceCard>
              <div className="space-y-2">
                {intro.map((e) => (
                  <RenduElement key={e.id} noeud={e} />
                ))}
              </div>
            </SurfaceCard>
          )}

          {treemaps.length === 0 ? (
            <SurfaceCard>
              <p className="text-sm text-muted italic">
                Cet audit n'a pas de <code className="rounded bg-fg/10 px-1">treemap</code>.
              </p>
            </SurfaceCard>
          ) : (
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              {treemaps.map((e) => (
                <RenduElement key={e.id} noeud={e} />
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

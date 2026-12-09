import { useEffect, useState } from "react";
import { Badge } from "../../../components/ui";
import { presentationApi } from "../../../lib/bridge-api";
import type { Proposition } from "../../presentation/types";
import { Bloc, Cible, Pile } from "./cadre";

// Le module **Historique** — ce qui s'est passé sur ce projet.
//
// Trois sources déjà existantes, aucune nouvelle : les commits (git possède
// l'historique, décision n° 10), les décisions d'organisation (S74), et les
// anomalies (S10). Rien n'est recalculé ici.

export function HistoriqueCommits({ projetId }: { projetId: number }) {
  return (
    <Pile>
      <Bloc>
        <Cible
          nom="tableau-activite"
          projetId={projetId}
          sujet="activite-recente"
          libelle="Derniers commits"
        />
      </Bloc>
      <p className="px-1 text-[11px] text-muted">
        Lu directement dans git : Solo ne réimplémente ni le versioning ni le
        suivi d&apos;impact d&apos;une tâche.
      </p>
    </Pile>
  );
}

export function HistoriqueDecisions({ projetId }: { projetId: number }) {
  const [liste, setListe] = useState<Proposition[] | null>(null);

  useEffect(() => {
    let vivant = true;
    presentationApi
      .historiqueOrganisation(projetId)
      .then((l) => vivant && setListe(l))
      .catch(() => vivant && setListe([]));
    return () => {
      vivant = false;
    };
  }, [projetId]);

  if (!liste) {
    return (
      <Pile>
        <p className="text-xs text-muted">Chargement…</p>
      </Pile>
    );
  }

  if (liste.length === 0) {
    return (
      <Pile>
        <Bloc>
          <p className="text-sm text-muted">
            Aucune proposition d&apos;organisation. Solo ne réorganise jamais de
            lui-même : il constate, propose, et garde la réponse — oui comme non.
          </p>
        </Bloc>
      </Pile>
    );
  }

  const couleur = (statut: string) =>
    statut === "acceptee" ? "success" : statut === "refusee" ? "gray" : "warning";

  return (
    <Pile>
      {liste.map((p) => (
        <Bloc key={p.id}>
          <div className="mb-1.5 flex items-start gap-2">
            <Badge color={couleur(p.statut)} size="sm">
              {p.statut}
            </Badge>
            <span className="font-mono text-[11px] text-muted">
              {p.genre_motif} · {p.cible}
            </span>
            {p.decide_le && (
              <span className="ml-auto shrink-0 text-[11px] text-muted">
                {p.decide_le.slice(0, 10)}
              </span>
            )}
          </div>
          <p className="text-xs text-fg">{p.constat}</p>
          <p className="mt-1 text-xs text-muted">{p.autorise}</p>
          {p.applique && (
            <p className="mt-2 border-l-2 border-bord pl-2 text-[11px] text-muted">
              {p.applique}
            </p>
          )}
        </Bloc>
      ))}
      <p className="px-1 text-[11px] text-muted">
        Ce qui a été refusé est conservé autant que ce qui a été accepté : un
        refus non gardé se repose à l&apos;identique.
      </p>
    </Pile>
  );
}

export function HistoriqueAnomalies({ projetId }: { projetId: number }) {
  return (
    <Pile>
      <Bloc>
        <Cible
          nom="tableau-anomalies"
          projetId={projetId}
          sujet="anomalies"
          libelle="Ce qui n'est pas entré en silence"
        />
      </Bloc>
    </Pile>
  );
}

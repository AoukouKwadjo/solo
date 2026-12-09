import { ArrowDown } from "lucide-react";

import { Logo } from "../../components/Logo";

const s = (v: unknown, d = ""): string => (typeof v === "string" ? v : d);

interface Techno {
  nom: string;
  logo?: string;
  libs: string[];
}

interface Couche {
  nom: string;
  couleur: string;
  technos: Techno[];
}

function lireCouches(valeur: unknown): Couche[] {
  if (!Array.isArray(valeur)) return [];
  return valeur.map((c) => {
    const o = c as Record<string, unknown>;
    const technos = Array.isArray(o.technos) ? o.technos : [];
    return {
      nom: s(o.nom),
      couleur: s(o.couleur) || "#6366f1",
      technos: technos.map((t) => {
        const to = t as Record<string, unknown>;
        const libs = Array.isArray(to.libs) ? to.libs : [];
        return {
          nom: s(to.nom),
          logo: s(to.logo) || undefined,
          libs: libs.map((l) => s(l)).filter(Boolean),
        };
      }),
    };
  });
}

/** Graphe des technologies en couches (Frontend → Backend → Data…), chaque
 *  techno avec son logo (assets `public/`) et ses librairies clés. Données
 *  pilotées par le front-matter `couches` de `.solo/stack/technologie.md`. */
export function TechnologieGraphe({ couches: brut }: { couches: unknown }) {
  const couches = lireCouches(brut);
  if (couches.length === 0) return null;

  return (
    <div className="space-y-1">
      {couches.map((couche, i) => (
        <div key={couche.nom + i}>
          <div
            className="overflow-hidden border border-bord bg-surface"
            style={{ borderTop: `3px solid ${couche.couleur}` }}
          >
            <div
              className="px-3 py-1.5 text-[11px] font-semibold tracking-wide uppercase"
              style={{ color: couche.couleur }}
            >
              {couche.nom}
            </div>
            <div className="flex flex-wrap gap-2 px-3 pb-3">
              {couche.technos.map((t, j) => (
                <div
                  key={t.nom + j}
                  className="flex min-w-0 items-center gap-2 border border-bord bg-surface2 p-2"
                >
                  <Logo
                    nom={t.logo ?? t.nom}
                    couleur={couche.couleur}
                    alt={t.nom}
                  />
                  <div className="min-w-0">
                    <p className="truncate text-sm font-semibold text-fg">{t.nom}</p>
                    {t.libs.length > 0 && (
                      <div className="mt-1 flex flex-wrap gap-1">
                        {t.libs.map((lib) => (
                          <span
                            key={lib}
                            className="rounded bg-fg/10 px-1.5 py-0.5 text-[10px] text-muted"
                          >
                            {lib}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                </div>
              ))}
            </div>
          </div>

          {i < couches.length - 1 && (
            <div className="flex justify-center py-0.5 text-muted">
              <ArrowDown className="h-4 w-4" />
            </div>
          )}
        </div>
      ))}
    </div>
  );
}

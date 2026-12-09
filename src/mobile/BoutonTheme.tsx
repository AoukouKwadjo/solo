import { Moon, Sun } from "lucide-react";

import { useUiStore } from "../stores/ui";

/** Clair / sombre, à la taille d'un doigt. `clair` : pour l'en-tête coloré d'un
 *  projet, où l'icône doit rester blanche. */
export function BoutonTheme({ clair = false }: { clair?: boolean }) {
  const theme = useUiStore((s) => s.theme);
  const basculer = useUiStore((s) => s.basculerTheme);
  const Icone = theme === "clair" ? Moon : Sun;
  return (
    <button
      type="button"
      onClick={basculer}
      aria-label="Thème clair / sombre"
      className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-full ${
        clair ? "text-white active:bg-white/15" : "text-muted active:bg-surface2"
      }`}
    >
      <Icone className="h-5 w-5" />
    </button>
  );
}

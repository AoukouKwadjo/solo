import { useUiStore } from "../stores/ui";

/** Bouton de bascule clair/sombre. Flottant par défaut ; `enLigne` le laisse
 *  dans le flux de son conteneur, en blanc sur le fond indigo profond du coin
 *  de la liste des projets (identique dans les deux thèmes). */
export function ThemeToggle({ enLigne = false }: { enLigne?: boolean }) {
  const theme = useUiStore((s) => s.theme);
  const basculer = useUiStore((s) => s.basculerTheme);

  return (
    <button
      type="button"
      title="Thème clair / sombre"
      onClick={basculer}
      className={`flex h-9 w-9 items-center justify-center rounded-full border transition ${
        enLigne
          ? "shrink-0 border-white/25 bg-white/10 text-white hover:bg-white/20"
          : "absolute bottom-1 z-200 border-bord bg-negatif text-fg shadow-lg hover:bg-fg/10"
      }`}
    >
      {theme === "clair" ? "🌙" : "☀"}
    </button>
  );
}

// Store Zustand du domaine "ui" : thème clair/sombre (par défaut clair),
// persisté en localStorage et appliqué via la classe `.dark` sur <html>.

import { create } from "zustand";

export type Theme = "clair" | "sombre";

function appliquer(theme: Theme) {
  const el = document.documentElement;
  if (theme === "sombre") el.classList.add("dark");
  else el.classList.remove("dark");
}

const initial: Theme =
  (localStorage.getItem("solo-theme") as Theme | null) ?? "clair";
appliquer(initial);

interface UiState {
  theme: Theme;
  basculerTheme: () => void;
}

export const useUiStore = create<UiState>((set, get) => ({
  theme: initial,
  basculerTheme: () => {
    const theme: Theme = get().theme === "clair" ? "sombre" : "clair";
    localStorage.setItem("solo-theme", theme);
    appliquer(theme);
    set({ theme });
  },
}));

// Chaque fenêtre système a sa propre copie de ce store : basculer le thème dans
// l'une l'écrit en localStorage, et les autres l'apprennent par l'événement
// `storage`, que le navigateur n'envoie qu'aux AUTRES pages.
window.addEventListener("storage", (e) => {
  if (e.key !== "solo-theme" || (e.newValue !== "clair" && e.newValue !== "sombre")) return;
  appliquer(e.newValue);
  useUiStore.setState({ theme: e.newValue });
});

import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./lib/recharger-si-perime";
import "./index.css";

/** Dans un navigateur, l'adresse de Solo ouvre le **client web** (la PWA,
 *  `mobile.html`), qui prend la coquille du bureau sur un écran large et celle
 *  du téléphone sur un écran étroit. Cette page-ci reste celle de la fenêtre
 *  native et de ses fenêtres de projet (`#fenetre=`) ; `?bureau` la force dans
 *  un navigateur — c'est la seule façon d'y lancer ou synchroniser. */
function versWeb(): boolean {
  if ("__TAURI_INTERNALS__" in window || window.location.hash.includes("fenetre=")) return false;
  return !new URLSearchParams(window.location.search).has("bureau");
}

if (versWeb()) {
  window.location.replace("/mobile.html");
} else {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

// Une page ouverte avant un nouveau build réclame, au premier écran chargé à la
// demande (un diagramme, une page), un morceau de code dont le nom a changé :
// « Failed to fetch dynamically imported module ». Rien n'est cassé, la page
// est seulement périmée — on la recharge, une fois.
//
// Une fois seulement : si le morceau manque encore après rechargement, c'est
// une vraie panne, et l'erreur doit s'afficher plutôt que boucler.

const CLE = "solo-recharge-perime";

window.addEventListener("vite:preloadError", (e) => {
  if (sessionStorage.getItem(CLE)) return;
  sessionStorage.setItem(CLE, "1");
  e.preventDefault();
  window.location.reload();
});

// La page a tenu dix secondes : le prochain build pourra recharger à nouveau.
window.addEventListener("load", () => {
  window.setTimeout(() => sessionStorage.removeItem(CLE), 10_000);
});

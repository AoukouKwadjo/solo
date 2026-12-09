// Le jeton d'appareil du client web, quand il est ouvert par le réseau privé
// (Tailscale) depuis un téléphone jumelé.
//
// Le QR code du jumelage ouvre `http://<adresse Tailscale>:47821/mobile.html
// #jumelage=<jeton>`. La page le range ici, puis efface l'ancre : le jeton ne
// reste ni dans la barre d'adresse, ni dans l'historique. Le fragment (`#`)
// n'est jamais envoyé au serveur, ni écrit dans ses journaux.
//
// Rangé dans le stockage du navigateur (choix du développeur) : il survit au
// redémarrage du téléphone, et il est lisible par un script de la même
// origine — que seul l'agent sert. Il est révocable depuis la machine, et
// l'agent ne lui accorde ni runner, ni coffre, ni disque.

const CLE = "solo-jeton-appareil";

/** Sur la boucle locale, c'est le jeton maître (`/contexte`) qui fait foi : un
 *  jeton d'appareil n'y ouvre rien. */
function surLaBoucleLocale(): boolean {
  const h = window.location.hostname;
  return h === "127.0.0.1" || h === "localhost" || h === "tauri.localhost";
}

/** Range le jeton apporté par l'ancre du QR code, et efface l'ancre. À appeler
 *  avant tout appel à l'agent (`src/mobile/mode.ts`). */
export function recevoirJumelage(): void {
  const m = /^#jumelage=([0-9a-f]{64})$/.exec(window.location.hash);
  if (!m) return;
  localStorage.setItem(CLE, m[1]);
  history.replaceState(null, "", `${window.location.pathname}${window.location.search}#/`);
}

/** Le jeton d'appareil, s'il y en a un et qu'il a un sens ici. */
export function jetonAppareil(): string | null {
  if (surLaBoucleLocale()) return null;
  return localStorage.getItem(CLE);
}

/** Oublie le jeton (révoqué, ou refusé) : il faudra rescanner le QR code. */
export function oublierJetonAppareil(): void {
  localStorage.removeItem(CLE);
}

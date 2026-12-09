// Importé EN PREMIER par `main.tsx` : les imports s'évaluent dans l'ordre, donc
// le mode est fixé avant qu'aucun composant partagé ne soit chargé.
import { recevoirJumelage } from "../lib/appareil";
import { definirModeClient } from "../lib/mode-client";

definirModeClient("mobile");
// Ouvert par le QR code d'un jumelage : le jeton est rangé, l'ancre effacée,
// avant le premier appel à l'agent.
recevoirJumelage();

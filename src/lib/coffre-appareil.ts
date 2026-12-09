/**
 * Lire un secret du coffre **au téléphone**, à la demande (décidé le
 * 2026-12-05) — seulement dans l'app, qui garde la clé de lecture dans le
 * Keystore d'Android (`SoloCoffre`, `MainActivity.Coffre`).
 *
 * ```text
 * page ── lire_secret ──▶ agent : la valeur, scellée pour la clé de l'appareil
 * page ── SoloCoffre.ouvrir ──▶ empreinte ou code (valable 5 min) ──▶ valeur
 * ```
 *
 * La valeur ne vit qu'en mémoire, le temps de l'afficher : rien n'est rangé
 * dans le stockage du navigateur. Seule la clé **publique** y est notée, pour
 * ne la renvoyer à l'agent que si elle a changé.
 */
import { coffreAppareilApi, type LectureScellee } from "./bridge-api";

interface PontCoffre {
  cle(): string;
  ouvrir(id: string, lecture: string, contexte: string): string;
}

declare global {
  interface Window {
    SoloCoffre?: PontCoffre;
  }
}

const CLE_ENREGISTREE = "solo:cle-lecture";

/** Vrai dans l'app du téléphone : le coffre peut s'y lire. */
export function lectureDisponible(): boolean {
  return typeof window !== "undefined" && window.SoloCoffre !== undefined;
}

async function assurerCle(forcer = false): Promise<void> {
  const pont = window.SoloCoffre;
  if (!pont) throw new Error("Le coffre se lit dans l'app Solo du téléphone.");
  const r = JSON.parse(pont.cle()) as { cle?: string; erreur?: string };
  if (!r.cle) throw new Error(r.erreur ?? "Clé de lecture indisponible.");
  if (forcer || localStorage.getItem(CLE_ENREGISTREE) !== r.cle) {
    await coffreAppareilApi.enregistrerCle(r.cle);
    localStorage.setItem(CLE_ENREGISTREE, r.cle);
  }
}

class CleRecreee extends Error {}

function ouvrir(lecture: LectureScellee, contexte: string): Promise<string> {
  const pont = window.SoloCoffre;
  if (!pont) return Promise.reject(new Error("Le coffre se lit dans l'app Solo du téléphone."));
  const id = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
  return new Promise((resoudre, rejeter) => {
    const ecoute = (ev: Event) => {
      const d = (ev as CustomEvent<{ id?: string; valeur?: string; erreur?: string; recree?: boolean }>).detail;
      if (d?.id !== id) return;
      window.removeEventListener("solo-coffre", ecoute);
      if (typeof d.valeur === "string") resoudre(d.valeur);
      else rejeter(d.recree ? new CleRecreee(d.erreur) : new Error(d.erreur ?? "lecture impossible"));
    };
    window.addEventListener("solo-coffre", ecoute);
    const r = JSON.parse(pont.ouvrir(id, JSON.stringify(lecture), contexte)) as { erreur?: string };
    if (r.erreur) {
      window.removeEventListener("solo-coffre", ecoute);
      rejeter(new Error(r.erreur));
    }
  });
}

async function tenter(projetId: number, cle: string): Promise<string> {
  let lecture: LectureScellee;
  try {
    lecture = await coffreAppareilApi.lire(projetId, cle);
  } catch (e) {
    // L'agent ne connaît pas (ou plus) la clé de cet appareil.
    if (!String(e).includes("pas de clé de lecture")) throw e;
    await assurerCle(true);
    lecture = await coffreAppareilApi.lire(projetId, cle);
  }
  return ouvrir(lecture, `${projetId}:${cle}`);
}

/** La valeur d'une clé du coffre, après l'empreinte ou le code de l'appareil. */
export async function lireAuTelephone(projetId: number, cle: string): Promise<string> {
  await assurerCle();
  try {
    return await tenter(projetId, cle);
  } catch (e) {
    if (!(e instanceof CleRecreee)) throw e;
    // Le verrouillage de l'écran a changé : nouvelle clé, nouvelle lecture.
    await assurerCle(true);
    return tenter(projetId, cle);
  }
}

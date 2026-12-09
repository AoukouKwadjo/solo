// Le sceau, côté appareil : chiffrer un secret **pour la machine** avant de le
// mettre en file (cf. `crates/solo-core/src/vault/sceau.rs`, même algorithme).
//
//   ECDH P-256 éphémère → HKDF-SHA256 (info « solo-sceau-v1 ») → AES-256-GCM,
//   données associées « projet:clé ».
//
// En JavaScript pur (@noble) et non en WebCrypto : la PWA est servie en
// `http://` par Tailscale, et un navigateur n'y ouvre pas `crypto.subtle`.
// `crypto.getRandomValues`, lui, existe partout.
//
// La valeur en clair ne quitte jamais cette fonction : ni file, ni stockage.

import { gcm } from "@noble/ciphers/aes.js";
import { p256 } from "@noble/curves/nist.js";
import { hkdf } from "@noble/hashes/hkdf.js";
import { sha256 } from "@noble/hashes/sha2.js";

export interface Scelle {
  epk: string;
  nonce: string;
  chiffre: string;
}

const INFO = new TextEncoder().encode("solo-sceau-v1");

function b64(o: Uint8Array): string {
  let s = "";
  for (const x of o) s += String.fromCharCode(x);
  return btoa(s);
}

function deB64(s: string): Uint8Array {
  return Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
}

/** Les données associées : la destination exacte du secret. */
export function contexteSceau(projetId: number, cle: string): string {
  return `${projetId}:${cle}`;
}

/** Scelle `valeur` pour la clé publique de la machine (SEC1, base64). */
export function sceller(clePublique: string, valeur: string, contexte: string): Scelle {
  const ephemere = p256.utils.randomSecretKey();
  // Le point partagé compressé ; son abscisse est le secret ECDH (comme
  // `raw_secret_bytes` côté Rust).
  const partage = p256.getSharedSecret(ephemere, deB64(clePublique), true).slice(1);
  const cle = hkdf(sha256, partage, undefined, INFO, 32);
  const nonce = crypto.getRandomValues(new Uint8Array(12));
  const chiffre = gcm(cle, nonce, new TextEncoder().encode(contexte)).encrypt(new TextEncoder().encode(valeur));
  return { epk: b64(p256.getPublicKey(ephemere, false)), nonce: b64(nonce), chiffre: b64(chiffre) };
}

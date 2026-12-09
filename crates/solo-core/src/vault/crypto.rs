//! Crypto du Vault : clé maître (keyring OS) + AES-256-GCM.
// SECURITY: la clé maître ne touche jamais le disque (vit dans le keyring OS).
// Les valeurs sont chiffrées avant écriture ; on ne logue jamais ni la clé ni la
// valeur en clair. Cf. .claude/rules/security.md.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::rngs::OsRng;
use rand::RngCore;

use crate::error::AppResult;

const SERVICE_KEYRING: &str = "solo-vault";
const ENTREE_KEYRING: &str = "cle-maitre";

/// Récupère la clé maître (32 o) depuis le keyring OS, ou la **crée** au premier
/// usage (aléatoire) et la persiste dans le keyring.
// SECURITY: clé 256 bits aléatoire stockée dans le keyring OS (jamais en fichier).
fn cle_maitre() -> AppResult<[u8; 32]> {
    let entree = keyring::Entry::new(SERVICE_KEYRING, ENTREE_KEYRING)
        .map_err(|e| anyhow::anyhow!("keyring: {e}"))?;
    match entree.get_password() {
        Ok(b64) => {
            let octets = B64.decode(b64).map_err(anyhow::Error::from)?;
            octets
                .try_into()
                .map_err(|_| anyhow::anyhow!("clé maître invalide dans le keyring").into())
        }
        Err(keyring::Error::NoEntry) => {
            let mut cle = [0u8; 32];
            OsRng.fill_bytes(&mut cle);
            entree
                .set_password(&B64.encode(cle))
                .map_err(|e| anyhow::anyhow!("keyring (écriture) : {e}"))?;
            Ok(cle)
        }
        Err(e) => Err(anyhow::anyhow!("keyring (lecture) : {e}").into()),
    }
}

/// Chiffre `valeur` avec une clé donnée → (nonce base64, ciphertext base64).
fn chiffrer_avec(cle: &[u8; 32], valeur: &str) -> AppResult<(String, String)> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(cle));
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let chiffre = cipher
        .encrypt(Nonce::from_slice(&nonce), valeur.as_bytes())
        // SECURITY: pas de log de la valeur en cas d'échec.
        .map_err(|_| anyhow::anyhow!("chiffrement échoué"))?;
    Ok((B64.encode(nonce), B64.encode(chiffre)))
}

/// Déchiffre (nonce base64, ciphertext base64) avec une clé donnée → valeur.
fn dechiffrer_avec(cle: &[u8; 32], nonce_b64: &str, chiffre_b64: &str) -> AppResult<String> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(cle));
    let nonce = B64.decode(nonce_b64).map_err(anyhow::Error::from)?;
    let chiffre = B64.decode(chiffre_b64).map_err(anyhow::Error::from)?;
    let clair = cipher
        .decrypt(Nonce::from_slice(&nonce), chiffre.as_ref())
        .map_err(|_| anyhow::anyhow!("déchiffrement échoué (clé absente ou données altérées)"))?;
    String::from_utf8(clair).map_err(|_| anyhow::anyhow!("valeur déchiffrée non-UTF8").into())
}

/// Chiffre une valeur avec la clé maître du keyring.
pub fn chiffrer(valeur: &str) -> AppResult<(String, String)> {
    chiffrer_avec(&cle_maitre()?, valeur)
}

/// Déchiffre une valeur avec la clé maître du keyring.
pub fn dechiffrer(nonce_b64: &str, chiffre_b64: &str) -> AppResult<String> {
    dechiffrer_avec(&cle_maitre()?, nonce_b64, chiffre_b64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_chiffre_dechiffre() {
        // Clé fixe → testable sans toucher au keyring OS.
        let cle = [7u8; 32];
        let (nonce, chiffre) = chiffrer_avec(&cle, "mon-mot-de-passe").unwrap();
        assert_ne!(chiffre, "mon-mot-de-passe"); // stocké chiffré
        let clair = dechiffrer_avec(&cle, &nonce, &chiffre).unwrap();
        assert_eq!(clair, "mon-mot-de-passe");
    }

    #[test]
    fn mauvaise_cle_echoue() {
        let (nonce, chiffre) = chiffrer_avec(&[1u8; 32], "secret").unwrap();
        assert!(dechiffrer_avec(&[2u8; 32], &nonce, &chiffre).is_err());
    }
}

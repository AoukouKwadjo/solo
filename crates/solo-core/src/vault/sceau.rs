//! Le **sceau** : un secret chiffré **pour la machine** par un appareil.
//!
//! Un téléphone ne lit pas le coffre et ne lui écrit pas directement : ce qu'il
//! fait sur la machine lui est proposé, rangé en file en attendant qu'on le
//! confirme devant elle (`commande_en_attente`). Un mot de passe ne peut pas y
//! être rangé en clair (`security.md` n° 1) — ni là, ni dans la file que le
//! téléphone garde hors connexion. Il voyage donc **scellé** :
//!
//! ```text
//! appareil                                    machine
//! éphémère (e, E) ── ECDH(e, M) ─┐            privée m (keyring), publique M
//!                                HKDF-SHA256 ─▶ clé AES-256-GCM
//! { E, nonce, chiffre }  ── file ──▶  ECDH(m, E) ─▶ même clé ─▶ valeur
//! ```
//!
//! Les données associées (`contexte`, « projet:clé ») lient le chiffré à sa
//! destination : un sceau ne s'ouvre pas sous une autre clé que la sienne.
// SECURITY: la clé privée ne touche jamais le disque (keyring OS, comme la clé
// maître) ; la valeur ouverte ne vit qu'en mémoire, le temps de la ranger au
// coffre. La clé publique n'est pas un secret : n'importe quel appareil peut la
// lire, elle ne permet que de sceller.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use hkdf::Hkdf;
use p256::{PublicKey, SecretKey};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::error::AppResult;

const SERVICE_KEYRING: &str = "solo-vault";
const ENTREE_KEYRING: &str = "cle-sceau";
/// Change si l'algorithme change : un vieux sceau échoue au lieu d'être mal lu.
const INFO: &[u8] = b"solo-sceau-v1";

/// Ce que l'appareil envoie : rien de lisible sans la clé privée de la machine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scelle {
    /// Clé publique éphémère de l'appareil, SEC1 non compressée, base64.
    pub epk: String,
    pub nonce: String,
    pub chiffre: String,
}

/// Les données associées d'un secret : sa destination exacte.
pub fn contexte(projet_id: i64, cle: &str) -> String {
    format!("{projet_id}:{cle}")
}

fn cle_aes(prive: &SecretKey, epk: &PublicKey) -> AppResult<[u8; 32]> {
    let partage = p256::ecdh::diffie_hellman(prive.to_nonzero_scalar(), epk.as_affine());
    let mut cle = [0u8; 32];
    Hkdf::<Sha256>::new(None, partage.raw_secret_bytes())
        .expand(INFO, &mut cle)
        .map_err(|_| anyhow::anyhow!("sceau : dérivation impossible"))?;
    Ok(cle)
}

/// Ouvre un sceau avec une clé privée donnée (pur : testable sans keyring).
pub fn ouvrir_avec(prive: &SecretKey, scelle: &Scelle, contexte: &str) -> AppResult<String> {
    let epk_octets = B64.decode(&scelle.epk).map_err(anyhow::Error::from)?;
    let epk = PublicKey::from_sec1_bytes(&epk_octets)
        .map_err(|_| anyhow::anyhow!("sceau : clé éphémère invalide"))?;
    let nonce = B64.decode(&scelle.nonce).map_err(anyhow::Error::from)?;
    if nonce.len() != 12 {
        return Err(anyhow::anyhow!("sceau : nonce invalide").into());
    }
    let chiffre = B64.decode(&scelle.chiffre).map_err(anyhow::Error::from)?;
    let cle = cle_aes(prive, &epk)?;
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&cle));
    let clair = cipher
        .decrypt(Nonce::from_slice(&nonce), Payload { msg: &chiffre, aad: contexte.as_bytes() })
        .map_err(|_| anyhow::anyhow!("sceau : ne s'ouvre pas (autre machine, ou autre destination)"))?;
    String::from_utf8(clair).map_err(|_| anyhow::anyhow!("sceau : valeur illisible").into())
}

/// Scelle une valeur pour une clé publique — ce que fait l'appareil, en
/// WebCrypto. Ici pour les tests, et pour le jour où un client Rust scellera.
pub fn sceller_pour(publique: &PublicKey, valeur: &str, contexte: &str) -> AppResult<Scelle> {
    let ephemere = SecretKey::random(&mut OsRng);
    let cle = cle_aes(&ephemere, publique)?;
    let mut nonce = [0u8; 12];
    rand::RngCore::fill_bytes(&mut OsRng, &mut nonce);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&cle));
    let chiffre = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: valeur.as_bytes(), aad: contexte.as_bytes() })
        .map_err(|_| anyhow::anyhow!("sceau : chiffrement impossible"))?;
    Ok(Scelle {
        epk: B64.encode(ephemere.public_key().to_sec1_bytes()),
        nonce: B64.encode(nonce),
        chiffre: B64.encode(chiffre),
    })
}

/// La clé privée du sceau, créée au premier usage, gardée dans le keyring.
// SECURITY: même régime que la clé maître — keyring OS, jamais un fichier.
fn cle_privee() -> AppResult<SecretKey> {
    let entree = keyring::Entry::new(SERVICE_KEYRING, ENTREE_KEYRING)
        .map_err(|e| anyhow::anyhow!("keyring: {e}"))?;
    match entree.get_password() {
        Ok(b64) => {
            let octets = B64.decode(b64).map_err(anyhow::Error::from)?;
            SecretKey::from_slice(&octets)
                .map_err(|_| anyhow::anyhow!("clé du sceau invalide dans le keyring").into())
        }
        Err(keyring::Error::NoEntry) => {
            let cle = SecretKey::random(&mut OsRng);
            entree
                .set_password(&B64.encode(cle.to_bytes()))
                .map_err(|e| anyhow::anyhow!("keyring (écriture) : {e}"))?;
            Ok(cle)
        }
        Err(e) => Err(anyhow::anyhow!("keyring (lecture) : {e}").into()),
    }
}

/// La clé publique que les appareils utilisent pour sceller (SEC1 non
/// compressée, base64 — le format « raw » de WebCrypto).
pub fn cle_publique() -> AppResult<String> {
    Ok(B64.encode(cle_privee()?.public_key().to_sec1_bytes()))
}

/// Ouvre un sceau adressé à cette machine.
pub fn ouvrir(scelle: &Scelle, contexte: &str) -> AppResult<String> {
    ouvrir_avec(&cle_privee()?, scelle, contexte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_sceau_s_ouvre_avec_la_bonne_cle_et_la_bonne_destination() {
        let machine = SecretKey::random(&mut OsRng);
        let s = sceller_pour(&machine.public_key(), "mot de passe", &contexte(3, "DB_PASSWORD")).unwrap();
        assert_eq!(ouvrir_avec(&machine, &s, &contexte(3, "DB_PASSWORD")).unwrap(), "mot de passe");
        assert!(!s.chiffre.contains("mot"), "rien de lisible");
    }

    /// Un sceau produit par `src/lib/sceau.ts` (l'appareil) : les deux côtés
    /// parlent le même algorithme. Clé privée de test : les octets 1 à 32.
    #[test]
    fn un_sceau_de_l_appareil_s_ouvre_ici() {
        let prive = SecretKey::from_slice(&(1u8..=32).collect::<Vec<_>>()).unwrap();
        let s = Scelle {
            epk: "BNeJsbo9bTNSPl5ARGqQqtzZRnd3lwA2mq8TqqnL4CcIrqXKVZ8pGUZqoVJJi6MFizgINur3hoW3/EVDA2BiOAU=".into(),
            nonce: "9yyGJAL8waSxsAAV".into(),
            chiffre: "Puw+TcwgY6UA/XyewiJ9Phk7+UUuwyjAlbXc/3KvPg==".into(),
        };
        assert_eq!(ouvrir_avec(&prive, &s, &contexte(7, "DB_PASSWORD")).unwrap(), "mot de passe é");
    }

    #[test]
    fn un_sceau_ne_s_ouvre_pas_ailleurs() {
        let machine = SecretKey::random(&mut OsRng);
        let autre = SecretKey::random(&mut OsRng);
        let s = sceller_pour(&machine.public_key(), "x", &contexte(3, "A")).unwrap();
        assert!(ouvrir_avec(&autre, &s, &contexte(3, "A")).is_err(), "autre machine");
        assert!(ouvrir_avec(&machine, &s, &contexte(3, "B")).is_err(), "autre clé");
        assert!(ouvrir_avec(&machine, &s, &contexte(4, "A")).is_err(), "autre projet");
    }
}

//! La **lecture** : un secret du coffre scellé pour un appareil qui le demande.
//!
//! Le sceau (`vault::sceau`) va du téléphone vers la machine ; la lecture fait
//! le chemin inverse, à la demande (décidé le 2026-12-05) :
//!
//! ```text
//! appareil (app)                               agent détenteur du coffre
//! Keystore : paire RSA, privée inutilisable
//! sans empreinte / code (5 min)  ── publique ──▶ appareil.cle_lecture
//!                                               valeur ─ AES-256-GCM (clé K aléatoire,
//!                                                         données associées « projet:clé »)
//! { cle: RSA-OAEP(K), nonce, chiffre } ◀────────  K ─ RSA-OAEP(SHA-256, MGF1-SHA-1)
//! empreinte ─▶ Keystore ouvre K ─▶ valeur, en mémoire, masquée après lecture
//! ```
//!
//! Le scellement vise la clé **de l'appareil**, pas la machine : tout agent qui
//! détient le coffre (la machine aujourd'hui, un agent en ligne demain) sert
//! le même protocole.
//!
//! MGF1-SHA-1 n'est pas un choix de robustesse mais de compatibilité : c'est le
//! seul que le Keystore Android accepte avant Android 14. OAEP avec SHA-256
//! reste sûr avec ce masque (la sécurité d'OAEP ne repose pas sur la résistance
//! aux collisions de MGF1).
// SECURITY: la valeur en clair ne vit qu'en mémoire, le temps de la sceller ; la
// réponse ne contient rien de lisible sans la clé privée de l'appareil, qui ne
// quitte pas son Keystore. Une clé trop courte est refusée à l'enregistrement.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::rngs::OsRng;
use rand::RngCore;
use rsa::pkcs8::DecodePublicKey;
use rsa::traits::PublicKeyParts;
use rsa::{Oaep, RsaPublicKey};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::Sha256;

use crate::error::AppResult;

/// En deçà, la clé d'un appareil est refusée.
pub const BITS_MIN: usize = 2048;

/// Ce que reçoit l'appareil : rien de lisible sans sa clé privée.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lecture {
    /// La clé AES chiffrée pour l'appareil (RSA-OAEP), base64.
    pub cle: String,
    pub nonce: String,
    pub chiffre: String,
}

fn padding() -> Oaep {
    Oaep::new_with_mgf_hash::<Sha256, Sha1>()
}

/// La clé publique d'un appareil (SPKI DER en base64), si elle est utilisable.
pub fn cle_publique(spki: &str) -> AppResult<RsaPublicKey> {
    let der = B64
        .decode(spki.trim())
        .map_err(|_| anyhow::anyhow!("clé de lecture : base64 invalide"))?;
    let cle = RsaPublicKey::from_public_key_der(&der)
        .map_err(|_| anyhow::anyhow!("clé de lecture : clé publique RSA attendue"))?;
    if cle.size() * 8 < BITS_MIN {
        return Err(anyhow::anyhow!("clé de lecture trop courte (au moins {BITS_MIN} bits)").into());
    }
    Ok(cle)
}

/// Scelle `valeur` pour l'appareil, liée à sa destination (`contexte`).
pub fn sceller(spki: &str, valeur: &str, contexte: &str) -> AppResult<Lecture> {
    let publique = cle_publique(spki)?;
    let mut k = [0u8; 32];
    OsRng.fill_bytes(&mut k);
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let chiffre = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&k))
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload { msg: valeur.as_bytes(), aad: contexte.as_bytes() },
        )
        .map_err(|_| anyhow::anyhow!("lecture : chiffrement impossible"))?;
    let enveloppe = publique
        .encrypt(&mut OsRng, padding(), &k)
        .map_err(|_| anyhow::anyhow!("lecture : scellement impossible"))?;
    Ok(Lecture {
        cle: B64.encode(enveloppe),
        nonce: B64.encode(nonce),
        chiffre: B64.encode(chiffre),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::pkcs8::EncodePublicKey;
    use rsa::RsaPrivateKey;

    /// Ce que fait l'appareil, pour vérifier qu'il retrouve la valeur.
    fn ouvrir(prive: &RsaPrivateKey, l: &Lecture, contexte: &str) -> Option<String> {
        let k = prive.decrypt(padding(), &B64.decode(&l.cle).ok()?).ok()?;
        let clair = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&k))
            .decrypt(
                Nonce::from_slice(&B64.decode(&l.nonce).ok()?),
                Payload { msg: &B64.decode(&l.chiffre).ok()?, aad: contexte.as_bytes() },
            )
            .ok()?;
        String::from_utf8(clair).ok()
    }

    fn paire(bits: usize) -> (RsaPrivateKey, String) {
        let prive = RsaPrivateKey::new(&mut OsRng, bits).unwrap();
        let spki = B64.encode(prive.to_public_key().to_public_key_der().unwrap().as_bytes());
        (prive, spki)
    }

    #[test]
    fn seul_l_appareil_retrouve_la_valeur_et_pour_sa_destination() {
        let (prive, spki) = paire(2048);
        let l = sceller(&spki, "mot de passe é", "3:DB_PASSWORD").unwrap();
        assert!(!format!("{l:?}").contains("mot de passe"));
        assert_eq!(ouvrir(&prive, &l, "3:DB_PASSWORD").as_deref(), Some("mot de passe é"));
        assert_eq!(ouvrir(&prive, &l, "3:AUTRE"), None, "liée à sa destination");
        let (autre, _) = paire(2048);
        assert_eq!(ouvrir(&autre, &l, "3:DB_PASSWORD"), None, "un autre appareil n'ouvre rien");
    }

    #[test]
    fn une_cle_courte_ou_illisible_est_refusee() {
        let (_, courte) = paire(1024);
        assert!(cle_publique(&courte).is_err());
        assert!(cle_publique("pas du base64 !").is_err());
        assert!(cle_publique(&B64.encode(b"pas une cle")).is_err());
    }
}

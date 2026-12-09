//! Le téléphone lit le coffre, à la demande (décidé le 2026-12-05).
//!
//! Ce que ces tests doivent prouver : une valeur ne sort que **scellée** pour
//! la clé enregistrée par l'appareil qui la demande ; sans clé, rien ; une clé
//! « machine seulement » ne sort jamais ; la lecture n'existe que sur la porte
//! Tailscale, jamais avec le jeton maître ; la révocation la coupe aussitôt.

use std::sync::Arc;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rsa::pkcs8::EncodePublicKey;
use rsa::{Oaep, RsaPrivateKey};
use serde_json::{json, Value};
use tower::ServiceExt;

use solo_agent::capacites::Capacites;
use solo_agent::http::{self, EN_TETE_JETON};

const MAITRE: &str = "jeton-maitre-de-test-0123456789";
const VALEUR: &str = "s3cret-de-prod-é";

async fn appeler(routeur: &axum::Router, commande: &str, args: Value, jeton: &str) -> (StatusCode, String) {
    let requete = Request::builder()
        .method("POST")
        .uri(format!("/ipc/{commande}"))
        .header("content-type", "application/json")
        .header(EN_TETE_JETON, jeton)
        .body(Body::from(args.to_string()))
        .unwrap();
    let reponse = routeur.clone().oneshot(requete).await.unwrap();
    let statut = reponse.status();
    let corps = axum::body::to_bytes(reponse.into_body(), usize::MAX).await.unwrap();
    (statut, String::from_utf8(corps.to_vec()).unwrap())
}

/// Ce que fait le Keystore du téléphone après l'empreinte.
fn ouvrir(prive: &RsaPrivateKey, lecture: &Value, contexte: &str) -> String {
    let b = |c: &str| B64.decode(lecture[c].as_str().unwrap()).unwrap();
    let k = prive.decrypt(Oaep::new_with_mgf_hash::<sha2::Sha256, sha1::Sha1>(), &b("cle")).unwrap();
    let clair = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&k))
        .decrypt(Nonce::from_slice(&b("nonce")), Payload { msg: &b("chiffre"), aad: contexte.as_bytes() })
        .unwrap();
    String::from_utf8(clair).unwrap()
}

fn spki(prive: &RsaPrivateKey) -> String {
    B64.encode(prive.to_public_key().to_public_key_der().unwrap().as_bytes())
}

#[tokio::test]
async fn le_telephone_lit_un_secret_scelle_pour_lui_et_rien_d_autre() {
    let e = http::Etat {
        db: solo_core::db::connect_test().await,
        jeton: Arc::new(MAITRE.to_string()),
        capacites: Capacites::machine(),
    };
    let local = http::routeur(e.clone(), None);
    let reseau = http::routeur_reseau(e.clone(), None);
    let dossier = std::env::temp_dir().join(format!(
        "solo-lecture-{}-{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let (_, corps) = appeler(
        &local,
        "creer_projet",
        json!({ "nouveau": { "nom": "TMS", "chemin": dossier.to_string_lossy(), "type_projet": null, "description": null } }),
        MAITRE,
    )
    .await;
    let projet = serde_json::from_str::<Value>(&corps).unwrap()["id"].as_i64().unwrap();
    for (cle, valeur) in [("DB_PASSWORD", VALEUR), ("CLE_PRIVEE_SSH", "ne-sort-jamais")] {
        let (statut, corps) = appeler(
            &local,
            "definir_secret",
            json!({ "projetId": projet, "cle": cle, "libelle": null, "valeur": valeur }),
            MAITRE,
        )
        .await;
        assert_eq!(statut, StatusCode::OK, "{corps}");
    }
    let (statut, corps) = appeler(
        &local,
        "definir_portee_secret",
        json!({ "projetId": projet, "cle": "CLE_PRIVEE_SSH", "machineSeulement": true }),
        MAITRE,
    )
    .await;
    assert_eq!(statut, StatusCode::OK, "{corps}");

    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let lire = |cle: &str| json!({ "projetId": projet, "cle": cle });

    // Sans clé de lecture enregistrée : rien.
    let (statut, corps) = appeler(&reseau, "lire_secret", lire("DB_PASSWORD"), &j.jeton).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);
    assert!(corps.contains("pas de clé de lecture") && !corps.contains(VALEUR), "{corps}");

    // Une clé trop courte est refusée ; une vraie est enregistrée.
    let courte = RsaPrivateKey::new(&mut rand::rngs::OsRng, 1024).unwrap();
    let (statut, _) = appeler(&reseau, "enregistrer_cle_lecture", json!({ "cle": spki(&courte) }), &j.jeton).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);
    let prive = RsaPrivateKey::new(&mut rand::rngs::OsRng, 2048).unwrap();
    let (statut, corps) = appeler(&reseau, "enregistrer_cle_lecture", json!({ "cle": spki(&prive) }), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");

    // Les noms des clés, et lesquelles se lisent — jamais une valeur.
    let (statut, corps) = appeler(&reseau, "cles_lisibles", json!({ "projetId": projet }), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    assert!(!corps.contains(VALEUR) && !corps.contains("ne-sort-jamais"), "{corps}");
    let liste: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(liste["cleEnregistree"], true);
    let lisible = |cle: &str| {
        liste["cles"].as_array().unwrap().iter().find(|c| c["cle"] == cle).unwrap()["lisible"].clone()
    };
    assert_eq!(lisible("DB_PASSWORD"), true);
    assert_eq!(lisible("CLE_PRIVEE_SSH"), false);

    // La valeur arrive scellée : illisible dans la réponse, retrouvée par la clé.
    let (statut, corps) = appeler(&reseau, "lire_secret", lire("DB_PASSWORD"), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    assert!(!corps.contains(VALEUR), "{corps}");
    let lecture: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(ouvrir(&prive, &lecture, &format!("{projet}:DB_PASSWORD")), VALEUR);

    // Gardée sur la machine, ou absente : refusée sans rien révéler.
    for cle in ["CLE_PRIVEE_SSH", "INCONNUE"] {
        let (statut, corps) = appeler(&reseau, "lire_secret", lire(cle), &j.jeton).await;
        assert_eq!(statut, StatusCode::BAD_REQUEST, "{cle}");
        assert!(corps.contains("ne se lit pas au téléphone") && !corps.contains("ne-sort-jamais"), "{corps}");
    }

    // La lecture n'existe que sur la porte, avec un jeton d'appareil.
    let (statut, _) = appeler(&reseau, "lire_secret", lire("DB_PASSWORD"), MAITRE).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);
    let (statut, corps) = appeler(&local, "lire_secret", lire("DB_PASSWORD"), MAITRE).await;
    assert_ne!(statut, StatusCode::OK);
    assert!(!corps.contains("chiffre"), "{corps}");
    // Changer la portée d'une clé reste un geste de la machine.
    let (statut, _) = appeler(
        &reseau,
        "definir_portee_secret",
        json!({ "projetId": projet, "cle": "CLE_PRIVEE_SSH", "machineSeulement": false }),
        &j.jeton,
    )
    .await;
    assert_ne!(statut, StatusCode::OK);

    // Révoqué : plus rien.
    solo_core::appareil::revoquer(&e.db, j.appareil.id).await.unwrap();
    let (statut, _) = appeler(&reseau, "lire_secret", lire("DB_PASSWORD"), &j.jeton).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);
}

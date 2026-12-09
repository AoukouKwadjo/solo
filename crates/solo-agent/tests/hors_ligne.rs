//! Le hors-ligne du téléphone : l'instantané de la base.
//!
//! Ce que ces tests doivent prouver : la copie ne sort que par la porte réseau,
//! à un jeton d'appareil ; elle ne contient rien de ce qui ne voyage pas (ni
//! secret, ni appareil, ni file d'attente) ; et le **même répartiteur** que
//! l'agent, lancé sur la copie avec le profil d'un appareil, répond comme au
//! bureau — c'est ce que fera l'app du téléphone hors connexion.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use solo_agent::capacites::Capacites;
use solo_agent::http::{self, EN_TETE_JETON};
use solo_agent::ipc;

const MAITRE: &str = "jeton-maitre-de-test-0123456789";

async fn etat() -> http::Etat {
    http::Etat {
        db: solo_core::db::connect_test().await,
        jeton: Arc::new(MAITRE.to_string()),
        capacites: Capacites::machine(),
    }
}

async fn demander(routeur: &axum::Router, jeton: &str) -> (StatusCode, Vec<u8>) {
    let requete = Request::builder()
        .method("POST")
        .uri(solo_agent::instantane::ROUTE)
        .header(EN_TETE_JETON, jeton)
        .body(Body::empty())
        .unwrap();
    let reponse = routeur.clone().oneshot(requete).await.unwrap();
    let statut = reponse.status();
    let corps = axum::body::to_bytes(reponse.into_body(), usize::MAX).await.unwrap();
    (statut, corps.to_vec())
}

#[tokio::test]
async fn la_copie_ne_sort_que_vers_un_appareil_jumele() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let reseau = http::routeur_reseau(e.clone(), None);

    for jeton in ["", MAITRE, "0000"] {
        let (statut, corps) = demander(&reseau, jeton).await;
        assert_eq!(statut, StatusCode::UNAUTHORIZED, "« {jeton} »");
        assert!(corps.len() < 100, "aucune copie sans jeton d'appareil");
    }
    // La boucle locale ne la sert pas : la fenêtre a la base elle-même.
    let (statut, _) = demander(&http::routeur(e.clone(), None), MAITRE).await;
    assert_ne!(statut, StatusCode::OK);

    let (statut, corps) = demander(&reseau, &j.jeton).await;
    assert_eq!(statut, StatusCode::OK);
    assert!(corps.starts_with(b"SQLite format 3\0"), "un fichier SQLite complet");

    // Révoqué : plus rien.
    let id = solo_core::appareil::lister(&e.db).await.unwrap()[0].id;
    solo_core::appareil::revoquer(&e.db, id).await.unwrap();
    let (statut, _) = demander(&reseau, &j.jeton).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn le_repartiteur_repond_sur_la_copie_comme_au_bureau() {
    let e = etat().await;
    let db = &e.db;
    let creer = ipc::appeler(
        db,
        &Capacites::machine(),
        "creer_projet",
        json!({ "nouveau": { "nom": "Hors ligne", "chemin": "C:/tmp/hors-ligne" } }),
    )
    .await
    .unwrap();
    let projet = creer["id"].as_i64().unwrap();
    solo_core::projects::service::enregistrer_note(db, projet, None, "Compte rendu", "voir [[x]]")
        .await
        .unwrap();
    let j = solo_core::appareil::jumeler(db, "Téléphone").await.unwrap();

    let (statut, octets) = demander(&http::routeur_reseau(e.clone(), None), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK);
    let dossier = std::env::temp_dir().join(format!("solo-copie-test-{}", solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    let chemin = dossier.join("copie.db");
    std::fs::write(&chemin, &octets).unwrap();
    let copie = solo_core::db::connect(&chemin).await.unwrap();

    let profil = Capacites::appareil();
    let attendu = ipc::appeler(db, &profil, "lister_projets_avec_tags", Value::Null).await.unwrap();
    let obtenu = ipc::appeler(&copie, &profil, "lister_projets_avec_tags", Value::Null).await.unwrap();
    assert_eq!(obtenu, attendu, "même commande, même réponse");

    let notes = ipc::appeler(&copie, &profil, "lister_notes", json!({ "projetId": projet })).await.unwrap();
    assert_eq!(notes[0]["titre"], "Compte rendu");
    let note = ipc::appeler(&copie, &profil, "obtenir_note", json!({ "projetId": projet, "code": "compte-rendu" }))
        .await
        .unwrap();
    assert_eq!(note["corps"], "voir [[x]]");

    // Ce qui ne voyage pas n'y est pas (chaque table est vérifiée par le test du
    // cœur, `instantane::seul_le_perimetre_voyage`) : ici, l'appareil même qui
    // a demandé la copie.
    assert!(solo_core::appareil::lister(&copie).await.unwrap().is_empty());
    // Et ce qu'un appareil n'a pas le droit de faire reste refusé sur la copie.
    let refus = ipc::appeler(&copie, &profil, "executer_commande", json!({ "commande": "echo", "cwd": null })).await;
    assert!(refus.is_err());
    let _ = std::fs::remove_dir_all(&dossier);
}

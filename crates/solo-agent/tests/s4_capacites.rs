//! Test de session **S4** — phase D, tâche d'idéation `archi-capacites`.
//!
//! « Faire annoncer par le service ce dont l'appareil courant est capable […]
//! au lieu de supposer puis d'échouer. »
//!
//! Deux choses sont vérifiées ici, et la seconde compte autant que la première :
//! l'agent **annonce** ses capacités, et il **refuse** ce qu'il annonce ne pas
//! savoir faire. Une déclaration qu'on peut contourner est pire qu'absente —
//! elle donne au client une fausse assurance.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use solo_agent::capacites::Capacites;
use solo_agent::http::{self, EN_TETE_JETON};

const JETON: &str = "jeton-de-test-s4";

async fn routeur(capacites: Capacites) -> axum::Router {
    let db = solo_core::db::connect_test().await;
    http::routeur(
        http::Etat {
            db,
            jeton: Arc::new(JETON.to_string()),
            capacites,
        },
        None,
    )
}

async fn appeler(routeur: &axum::Router, commande: &str, args: Value) -> (StatusCode, String) {
    let reponse = routeur
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/ipc/{commande}"))
                .header("content-type", "application/json")
                .header(EN_TETE_JETON, JETON)
                .body(Body::from(args.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let statut = reponse.status();
    let corps = axum::body::to_bytes(reponse.into_body(), usize::MAX)
        .await
        .unwrap();
    (statut, String::from_utf8_lossy(&corps).to_string())
}

/// Les commandes que seul un agent de machine peut servir.
const SENSIBLES: [(&str, Value); 4] = [
    ("executer_commande", Value::Null),
    ("ouvrir_chemin", Value::Null),
    ("obtenir_secret", Value::Null),
    ("parcourir_dossier", Value::Null),
];

#[tokio::test]
async fn l_agent_de_machine_annonce_ce_qu_il_sait_faire() {
    let routeur = routeur(Capacites::machine()).await;
    let (statut, corps) = appeler(&routeur, "capacites", json!({})).await;
    assert_eq!(statut, StatusCode::OK);
    let c: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(c["deploiement"], "machine");
    assert_eq!(c["runner"], true);
    assert_eq!(c["coffre"], true);
    assert_eq!(c["disque"], true);
}

#[tokio::test]
async fn l_agent_en_ligne_annonce_qu_il_ne_touche_a_rien() {
    let routeur = routeur(Capacites::en_ligne()).await;
    let (_, corps) = appeler(&routeur, "capacites", json!({})).await;
    let c: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(c["deploiement"], "en-ligne");
    assert_eq!(c["runner"], false);
    assert_eq!(c["coffre"], false);
    assert_eq!(c["disque"], false);
}

#[tokio::test]
async fn l_agent_en_ligne_refuse_ce_qu_il_n_annonce_pas() {
    // Le point dur : l'annonce doit être contraignante. Un serveur qui dit
    // « je n'exécute rien » et exécute quand même serait le pire des deux mondes.
    let routeur = routeur(Capacites::en_ligne()).await;
    for (commande, _) in SENSIBLES {
        let (statut, corps) = appeler(&routeur, commande, json!({ "projet_id": 1 })).await;
        assert_eq!(
            statut,
            StatusCode::BAD_REQUEST,
            "{commande} aurait dû être refusée"
        );
        assert!(
            corps.contains("capacité indisponible"),
            "{commande} refusée pour une autre raison : {corps}"
        );
    }
}

#[tokio::test]
async fn la_connaissance_reste_lisible_en_ligne() {
    // Le déploiement en ligne n'est pas amputé de tout : il sert la connaissance.
    // Sans cette vérification, on pourrait « sécuriser » l'agent jusqu'à le
    // rendre inutile sans que rien ne le signale.
    let routeur = routeur(Capacites::en_ligne()).await;
    let (statut, _) = appeler(&routeur, "lister_projets", json!({})).await;
    assert_eq!(statut, StatusCode::OK);
}

#[tokio::test]
async fn deporter_le_choix_d_un_chemin_liste_les_racines() {
    // La deuxième issue : le navigateur n'a pas de sélecteur natif, mais l'agent
    // est sur la machine et sait lister. Sans chemin, on obtient les racines.
    let routeur = routeur(Capacites::machine()).await;
    let (statut, corps) = appeler(&routeur, "parcourir_dossier", json!({})).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    let p: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(p["chemin"], "");
    assert!(p["parent"].is_null());
    let entrees = p["entrees"].as_array().unwrap();
    assert!(!entrees.is_empty(), "au moins une racine");
    assert!(entrees.iter().all(|e| e["dossier"] == true));
}

#[tokio::test]
async fn deporter_le_choix_accepte_les_arguments_camel_du_front() {
    let routeur = routeur(Capacites::machine()).await;
    let temp = std::env::temp_dir().to_string_lossy().to_string();
    let (statut, corps) = appeler(
        &routeur,
        "parcourir_dossier",
        json!({ "chemin": temp, "dossiersSeulement": true }),
    )
    .await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    let p: Value = serde_json::from_str(&corps).unwrap();
    assert!(p["parent"].is_string(), "on doit pouvoir remonter");
    assert!(
        p["entrees"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["dossier"] == true),
        "dossiersSeulement doit écarter les fichiers"
    );
}

#[tokio::test]
async fn l_agent_en_ligne_ne_jumelle_ni_ne_confirme_rien() {
    let routeur = routeur(Capacites::en_ligne()).await;
    for commande in solo_agent::ipc::RESERVEES_MACHINE {
        let (statut, corps) = appeler(&routeur, commande, json!({ "nom": "x", "id": 1 })).await;
        assert_ne!(statut, StatusCode::OK, "{commande}");
        assert!(corps.contains("réservé à l'agent d'une machine"), "{commande} : {corps}");
    }
}

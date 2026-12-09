//! Test de session **S2** — phase D, tâche d'idéation `archi-base-agent`.
//!
//! Ce que la session doit prouver : l'agent, et non la fenêtre, détient les
//! données, et il les sert par un contrat de commandes protégé par jeton. Les
//! tests appellent le routeur directement (`oneshot`) : pas de socket, donc pas
//! de port occupé ni de course entre tests.
//!
//! Le critère « je ferme la fenêtre, l'agent tourne encore » se constate à la
//! main ; ce qui est automatisable, et l'est ici, c'est que la surface HTTP
//! rende exactement ce que rendait l'IPC.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use solo_agent::http::{self, EN_TETE_JETON};

const JETON: &str = "jeton-de-test-0123456789";

async fn routeur() -> axum::Router {
    let db = solo_core::db::connect_test().await;
    // Sans interface : cette session ne teste que le contrat.
    http::routeur(
        http::Etat {
            db,
            jeton: Arc::new(JETON.to_string()),
            capacites: solo_agent::capacites::Capacites::machine(),
        },
        None,
    )
}

/// POST /ipc/<commande> avec (ou sans) jeton.
async fn appeler(
    routeur: &axum::Router,
    commande: &str,
    args: Value,
    jeton: Option<&str>,
) -> (StatusCode, String) {
    let mut requete = Request::builder()
        .method("POST")
        .uri(format!("/ipc/{commande}"))
        .header("content-type", "application/json");
    if let Some(j) = jeton {
        requete = requete.header(EN_TETE_JETON, j);
    }
    let reponse = routeur
        .clone()
        .oneshot(requete.body(Body::from(args.to_string())).unwrap())
        .await
        .unwrap();
    let statut = reponse.status();
    let corps = axum::body::to_bytes(reponse.into_body(), usize::MAX)
        .await
        .unwrap();
    (statut, String::from_utf8(corps.to_vec()).unwrap())
}

#[tokio::test]
async fn la_sonde_de_vie_repond_sans_jeton() {
    // La fenêtre s'en sert pour savoir si un agent tourne déjà avant d'en lancer
    // un second : elle ne peut donc pas exiger de jeton.
    let reponse = routeur()
        .await
        .oneshot(Request::builder().uri("/sante").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(reponse.status(), StatusCode::OK);
    let corps = axum::body::to_bytes(reponse.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&corps).unwrap();
    assert_eq!(json["service"], "solo-agent");
    assert_eq!(json["statut"], "ok");
    // La fenêtre compare cette empreinte à la sienne pour remplacer un agent
    // périmé, et arrête l'ancien par son pid.
    assert_eq!(json["empreinte"], solo_agent::empreinte());
    assert_eq!(json["pid"], std::process::id());
}

#[test]
fn l_empreinte_suit_le_contrat_et_les_gabarits() {
    // Stable pour un même binaire : sinon la fenêtre relancerait l'agent à
    // chaque démarrage.
    assert_eq!(solo_agent::empreinte(), solo_agent::empreinte());
    assert_eq!(solo_agent::empreinte().len(), 16);
    // Les gabarits en font partie : c'est ce qui manquait quand un `solo-init`
    // écrivait les commandes d'un ancien binaire.
    assert_eq!(solo_core::EMPREINTE_GABARITS.len(), 16);
    assert!(solo_agent::ipc::COMMANDES.contains(&"personas_projet"));
}

#[tokio::test]
async fn le_contrat_exige_le_jeton() {
    let routeur = routeur().await;

    let (sans, _) = appeler(&routeur, "lister_projets", json!({}), None).await;
    assert_eq!(sans, StatusCode::UNAUTHORIZED, "sans jeton → refusé");

    let (faux, _) = appeler(&routeur, "lister_projets", json!({}), Some("mauvais")).await;
    assert_eq!(faux, StatusCode::UNAUTHORIZED, "mauvais jeton → refusé");

    let (bon, _) = appeler(&routeur, "lister_projets", json!({}), Some(JETON)).await;
    assert_eq!(bon, StatusCode::OK, "bon jeton → servi");
}

#[tokio::test]
async fn le_jeton_est_verifie_avant_toute_analyse_du_corps() {
    // Un extracteur typé rejetterait une requête mal formée avant d'avoir
    // regardé le jeton : on répondrait 415 à un appel non authentifié, ce qui
    // renseigne l'appelant sur la forme attendue. Le refus doit venir du jeton.
    let routeur = routeur().await;
    let reponse = routeur
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ipc/lister_projets")
                .body(Body::from("pas du json"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reponse.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn l_agent_ecrit_et_relit_dans_sa_base() {
    let routeur = routeur().await;

    let (statut, corps) = appeler(
        &routeur,
        "creer_projet",
        json!({ "nouveau": { "nom": "Mon projet", "chemin": "/tmp/mon-projet", "type": "tauri" } }),
        Some(JETON),
    )
    .await;
    assert_eq!(statut, StatusCode::OK, "création refusée : {corps}");
    let cree: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(cree["nom"], "Mon projet");
    assert_eq!(cree["type"], "tauri");

    let (_, corps) = appeler(&routeur, "lister_projets", json!({}), Some(JETON)).await;
    let projets: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(projets.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn accepte_les_arguments_camel_du_front() {
    // Tauri convertissait `projetId` → `projet_id` ; en HTTP c'est le dispatcher
    // qui le fait. Sans ça, tout le front serait à réécrire.
    let routeur = routeur().await;
    let (_, corps) = appeler(
        &routeur,
        "creer_projet",
        json!({ "nouveau": { "nom": "P", "chemin": "/tmp/p" } }),
        Some(JETON),
    )
    .await;
    let id = serde_json::from_str::<Value>(&corps).unwrap()["id"]
        .as_i64()
        .unwrap();

    let (statut, corps) = appeler(
        &routeur,
        "assigner_tag",
        json!({ "projetId": id, "libelle": "rust" }),
        Some(JETON),
    )
    .await;
    assert_eq!(statut, StatusCode::OK, "camelCase refusé : {corps}");
    assert_eq!(serde_json::from_str::<Value>(&corps).unwrap()["libelle"], "rust");
}

#[tokio::test]
async fn une_commande_inconnue_est_une_erreur_lisible() {
    let routeur = routeur().await;
    let (statut, corps) = appeler(&routeur, "faire_le_cafe", json!({}), Some(JETON)).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);
    assert!(corps.contains("commande inconnue"), "message obscur : {corps}");
}

#[tokio::test]
async fn le_contrat_couvre_toutes_les_commandes_annoncees() {
    // Garde de parité : `COMMANDES` est la liste publiée du contrat. Si une
    // commande y figure sans être servie, le front casserait en silence.
    let routeur = routeur().await;
    for commande in solo_agent::ipc::COMMANDES {
        let (statut, corps) = appeler(&routeur, commande, json!({}), Some(JETON)).await;
        assert_ne!(
            (statut, corps.contains("commande inconnue")),
            (StatusCode::BAD_REQUEST, true),
            "{commande} est annoncée mais pas servie"
        );
    }
}

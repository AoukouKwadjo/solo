//! Test de session **S3** — phase D, tâche d'idéation `archi-transport`.
//!
//! Le jalon de la vague 1 : « l'interface s'ouvre dans un navigateur et pilote
//! la machine ». Ce qui se vérifie automatiquement, c'est que l'agent **sert**
//! l'interface et donne à la page de quoi l'appeler ; le rendu à l'écran, lui,
//! se constate dans Chrome.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::Value;
use tower::ServiceExt;

use solo_agent::{http, interface};

const JETON: &str = "jeton-de-test-s3";

/// Interface bidon : quelques fichiers, comme en produirait Vite.
///
/// Un dossier **par appel** : les tests d'un même binaire tournent en parallèle,
/// et un dossier partagé les faisait se réécrire l'un l'autre — un test pouvait
/// lire un `index.html` tronqué pendant qu'un autre le récrivait. Symptôme
/// classique d'un test qui échoue une fois sur dix sans qu'on ait rien changé.
fn dossier_interface_jetable() -> PathBuf {
    static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_ui_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(dossier.join("assets")).unwrap();
    std::fs::write(dossier.join("index.html"), "<!doctype html><title>Solo</title>").unwrap();
    std::fs::write(dossier.join("assets/index.js"), "console.log('solo')").unwrap();
    dossier
}

async fn routeur(avec_interface: bool) -> axum::Router {
    let db = solo_core::db::connect_test().await;
    let interface = avec_interface.then(dossier_interface_jetable);
    http::routeur(
        http::Etat {
            db,
            jeton: Arc::new(JETON.to_string()),
            capacites: solo_agent::capacites::Capacites::machine(),
        },
        interface,
    )
}

async fn obtenir(routeur: &axum::Router, chemin: &str) -> (StatusCode, String) {
    let reponse = routeur
        .clone()
        .oneshot(Request::builder().uri(chemin).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let statut = reponse.status();
    let corps = axum::body::to_bytes(reponse.into_body(), usize::MAX)
        .await
        .unwrap();
    (statut, String::from_utf8_lossy(&corps).to_string())
}

#[tokio::test]
async fn l_agent_sert_la_page_de_l_interface() {
    let routeur = routeur(true).await;
    let (statut, corps) = obtenir(&routeur, "/").await;
    assert_eq!(statut, StatusCode::OK);
    assert!(corps.contains("<title>Solo</title>"), "page inattendue : {corps}");
}

#[tokio::test]
async fn l_agent_sert_les_ressources_de_l_interface() {
    let routeur = routeur(true).await;
    let (statut, corps) = obtenir(&routeur, "/assets/index.js").await;
    assert_eq!(statut, StatusCode::OK);
    assert!(corps.contains("solo"));
}

#[tokio::test]
async fn une_url_inconnue_revient_a_la_page_unique() {
    // L'interface est une page unique : une URL profonde ne doit pas donner 404,
    // sinon un rafraîchissement du navigateur casserait l'app.
    let routeur = routeur(true).await;
    let (statut, corps) = obtenir(&routeur, "/projet/42/fiche").await;
    assert_eq!(statut, StatusCode::OK);
    assert!(corps.contains("<title>Solo</title>"));
}

#[tokio::test]
async fn la_page_obtient_le_jeton_pour_appeler_le_contrat() {
    let routeur = routeur(true).await;
    let (statut, corps) = obtenir(&routeur, "/contexte").await;
    assert_eq!(statut, StatusCode::OK);
    let contexte: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(contexte["jeton"], JETON);
    // `base` vide = « même origine que la page », le cas du navigateur.
    assert_eq!(contexte["base"], "");
}

#[tokio::test]
async fn le_contrat_reste_servi_sans_interface() {
    // La fenêtre n'a pas besoin que l'agent serve une interface : sans dossier,
    // le contrat doit continuer de répondre, et une URL inconnue rendre 404.
    let routeur = routeur(false).await;
    let (statut, _) = obtenir(&routeur, "/sante").await;
    assert_eq!(statut, StatusCode::OK);
    let (statut, _) = obtenir(&routeur, "/").await;
    assert_eq!(statut, StatusCode::NOT_FOUND);
}

#[test]
fn l_interface_du_depot_est_trouvee_sans_configuration() {
    // En développement, `dist/` à la racine du dépôt doit suffire : c'est ce qui
    // permet d'alterner interface et fonctionnalité sans rien reconfigurer.
    // Si `dist/` n'a pas encore été construit, le test reste neutre.
    let depot = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .unwrap()
        .join("dist");
    if !depot.join("index.html").is_file() {
        return;
    }
    assert_eq!(
        interface::dossier_interface(),
        Some(depot),
        "l'agent doit trouver dist/ à la racine du dépôt"
    );
}

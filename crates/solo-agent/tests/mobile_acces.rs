//! Accès mobile par Tailscale — la porte réseau et ses jetons d'appareil.
//!
//! Ce que ces tests doivent prouver : sur la porte réseau, **seul** un jeton
//! d'appareil ouvre le contrat, il ne donne que le profil restreint (ni runner,
//! ni coffre, ni disque), il ne permet pas de gérer les appareils, et la
//! révocation agit aussitôt. Le jeton maître, lui, n'y passe pas — et
//! `/contexte`, qui le remet, n'y existe pas.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use solo_agent::capacites::Capacites;
use solo_agent::http::{self, EN_TETE_JETON};

const MAITRE: &str = "jeton-maitre-de-test-0123456789";

async fn etat() -> http::Etat {
    http::Etat {
        db: solo_core::db::connect_test().await,
        jeton: Arc::new(MAITRE.to_string()),
        capacites: Capacites::machine(),
    }
}

async fn envoyer(routeur: &axum::Router, requete: Request<Body>) -> (StatusCode, String) {
    let reponse = routeur.clone().oneshot(requete).await.unwrap();
    let statut = reponse.status();
    let corps = axum::body::to_bytes(reponse.into_body(), usize::MAX).await.unwrap();
    (statut, String::from_utf8(corps.to_vec()).unwrap())
}

async fn appeler(
    routeur: &axum::Router,
    commande: &str,
    args: Value,
    jeton: &str,
) -> (StatusCode, String) {
    let requete = Request::builder()
        .method("POST")
        .uri(format!("/ipc/{commande}"))
        .header("content-type", "application/json")
        .header(EN_TETE_JETON, jeton)
        .body(Body::from(args.to_string()))
        .unwrap();
    envoyer(routeur, requete).await
}

#[tokio::test]
async fn le_jeton_maitre_ne_passe_pas_la_porte_reseau() {
    let e = etat().await;
    let reseau = http::routeur_reseau(e.clone(), None);
    let (statut, _) = appeler(&reseau, "lister_projets", json!({}), MAITRE).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);

    // … alors qu'il ouvre la boucle locale, comme avant.
    let local = http::routeur(e, None);
    let (statut, _) = appeler(&local, "lister_projets", json!({}), MAITRE).await;
    assert_eq!(statut, StatusCode::OK);
}

#[tokio::test]
async fn la_porte_reseau_ne_remet_jamais_le_jeton_maitre() {
    let reseau = http::routeur_reseau(etat().await, None);
    for chemin in ["/contexte", "/sante"] {
        let requete = Request::builder().uri(chemin).body(Body::empty()).unwrap();
        let (statut, corps) = envoyer(&reseau, requete).await;
        assert_ne!(statut, StatusCode::OK, "{chemin} ne doit pas exister sur le réseau");
        assert!(!corps.contains(MAITRE));
    }
}

#[tokio::test]
async fn un_jeton_d_appareil_consulte_avec_le_profil_restreint() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let reseau = http::routeur_reseau(e, None);

    let (statut, corps) = appeler(&reseau, "lister_projets", json!({}), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");

    let (statut, corps) = appeler(&reseau, "capacites", json!({}), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK);
    let c: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(c["deploiement"], "appareil");
    assert_eq!(c["runner"], false);
    assert_eq!(c["coffre"], false);
    assert_eq!(c["disque"], false);
}

#[tokio::test]
async fn un_appareil_ne_lance_rien_et_ne_lit_aucun_secret() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let reseau = http::routeur_reseau(e, None);

    let (statut, corps) = appeler(
        &reseau,
        "executer_commande",
        json!({ "commande": "echo pirate" }),
        &j.jeton,
    )
    .await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);
    assert!(corps.contains("capacité indisponible"), "{corps}");

    let (statut, corps) =
        appeler(&reseau, "lister_secrets", json!({ "projetId": 1 }), &j.jeton).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);
    assert!(corps.contains("capacité indisponible"), "{corps}");
}

#[tokio::test]
async fn un_appareil_ne_gere_pas_les_appareils() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let reseau = http::routeur_reseau(e, None);
    for commande in solo_agent::ipc::RESERVEES_MACHINE {
        let (statut, _) = appeler(&reseau, commande, json!({ "nom": "x", "id": 1 }), &j.jeton).await;
        assert_eq!(statut, StatusCode::FORBIDDEN, "{commande} doit être refusée");
    }
}

#[tokio::test]
async fn la_revocation_ferme_aussitot() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let local = http::routeur(e.clone(), None);
    let reseau = http::routeur_reseau(e, None);

    let (statut, _) = appeler(&reseau, "lister_projets", json!({}), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK);

    // Révoquée depuis la machine, par le contrat local et le jeton maître.
    let (statut, corps) =
        appeler(&local, "revoquer_appareil", json!({ "id": j.appareil.id }), MAITRE).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");

    let (statut, _) = appeler(&reseau, "lister_projets", json!({}), &j.jeton).await;
    assert_eq!(statut, StatusCode::UNAUTHORIZED);

    let (statut, corps) = appeler(&local, "lister_appareils", json!({}), MAITRE).await;
    assert_eq!(statut, StatusCode::OK);
    let l: Value = serde_json::from_str(&corps).unwrap();
    assert!(l["appareils"][0]["revoque_le"].is_string());
}

// ── La file : un appareil propose, la machine décide ─────────────────────────

async fn appeler_action(
    routeur: &axum::Router,
    commande: &str,
    args: Value,
    jeton: &str,
    libelle: &str,
) -> (StatusCode, String) {
    let requete = Request::builder()
        .method("POST")
        .uri(format!("/ipc/{commande}?action={libelle}&projet=1"))
        .header("content-type", "application/json")
        .header(EN_TETE_JETON, jeton)
        .body(Body::from(args.to_string()))
        .unwrap();
    envoyer(routeur, requete).await
}

#[tokio::test]
async fn un_geste_d_appareil_est_propose_puis_execute_a_la_confirmation() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let local = http::routeur(e.clone(), None);
    let reseau = http::routeur_reseau(e, None);

    let (statut, corps) = appeler_action(
        &reseau,
        "executer_commande",
        json!({ "commande": "echo propose" }),
        &j.jeton,
        "Dire%20bonjour",
    )
    .await;
    assert_eq!(statut, StatusCode::ACCEPTED, "{corps}");
    let id = serde_json::from_str::<Value>(&corps).unwrap()["en_file"].as_i64().unwrap();

    // Le téléphone voit sa proposition, qui attend.
    let (statut, corps) = appeler(&reseau, "lister_file_commandes", json!({}), &j.jeton).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    let l: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(l["a_confirmer"], 1);
    assert_eq!(l["commandes"][0]["libelle"], "Dire bonjour");
    assert_eq!(l["commandes"][0]["appareil"], "Téléphone");
    assert_eq!(l["commandes"][0]["projet_id"], Value::Null, "projet inconnu : rangé sans projet, pas perdu");

    // Il ne peut pas la confirmer lui-même.
    let (statut, _) = appeler(&reseau, "confirmer_commande", json!({ "id": id }), &j.jeton).await;
    assert_eq!(statut, StatusCode::FORBIDDEN);

    // La machine confirme : la commande s'exécute, une fois.
    let (statut, corps) = appeler(&local, "confirmer_commande", json!({ "id": id }), MAITRE).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    let c: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(c["statut"], "executee", "{corps}");
    assert!(c["resultat"].as_str().unwrap().contains("propose"), "{corps}");

    let (statut, _) = appeler(&local, "confirmer_commande", json!({ "id": id }), MAITRE).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST, "une décision ne se refait pas");
}

#[tokio::test]
async fn un_geste_refuse_ne_s_execute_jamais() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let local = http::routeur(e.clone(), None);
    let reseau = http::routeur_reseau(e, None);
    let (_, corps) = appeler_action(
        &reseau,
        "lancer_app",
        json!({ "programme": "code" }),
        &j.jeton,
        "VS%20Code",
    )
    .await;
    let id = serde_json::from_str::<Value>(&corps).unwrap()["en_file"].as_i64().unwrap();
    let (statut, corps) = appeler(&local, "refuser_commande", json!({ "id": id }), MAITRE).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    assert_eq!(serde_json::from_str::<Value>(&corps).unwrap()["statut"], "refusee");
    let (statut, _) = appeler(&local, "confirmer_commande", json!({ "id": id }), MAITRE).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST, "refusée : elle ne se rattrape pas");
}

#[tokio::test]
async fn le_coffre_et_les_lectures_ne_se_proposent_pas() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let reseau = http::routeur_reseau(e, None);

    // Un secret : même déclaré comme geste, refusé — son résultat devrait voyager.
    let (statut, corps) =
        appeler_action(&reseau, "obtenir_secret", json!({ "projetId": 1, "cle": "x" }), &j.jeton, "Voir")
            .await;
    assert_eq!(statut, StatusCode::BAD_REQUEST, "{corps}");

    // Une lecture automatique (sans `action`) : refusée comme avant, rien en file.
    let (statut, _) =
        appeler(&reseau, "executer_commande", json!({ "commande": "git status" }), &j.jeton).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);
    let (_, corps) = appeler(&reseau, "lister_file_commandes", json!({}), &j.jeton).await;
    assert_eq!(serde_json::from_str::<Value>(&corps).unwrap()["a_confirmer"], 0);
}

#[tokio::test]
async fn le_squelette_et_le_scan_passent_par_la_file() {
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let reseau = http::routeur_reseau(e, None);
    let dossier = std::env::temp_dir().join(format!("solo-squelette-appareil-{}", std::process::id()));
    let infos = json!({ "infos": { "nom": "Essai", "chemin": dossier.to_string_lossy(), "commandes": [] } });

    // Sans geste : refusé, et rien n'est écrit sur la machine.
    let (statut, corps) = appeler(&reseau, "generer_squelette_projet", infos.clone(), &j.jeton).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST, "{corps}");
    assert!(!dossier.join(".solo").exists(), "un appareil n'écrit pas sur le disque");
    let (statut, _) = appeler(&reseau, "scanner_repertoire", json!({ "racine": "C:\\" }), &j.jeton).await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);

    // Comme geste : proposé à la machine, toujours rien d'écrit.
    let (statut, corps) =
        appeler_action(&reseau, "generer_squelette_projet", infos, &j.jeton, "Nouveau%20projet").await;
    assert_eq!(statut, StatusCode::ACCEPTED, "{corps}");
    assert!(!dossier.join(".solo").exists());
    let (statut, corps) =
        appeler_action(&reseau, "scanner_repertoire", json!({ "racine": "C:\\" }), &j.jeton, "Scanner").await;
    assert_eq!(statut, StatusCode::ACCEPTED, "{corps}");
}

#[tokio::test]
async fn un_appareil_propose_un_acces_et_un_secret_scelle_sans_rien_de_lisible() {
    use solo_core::vault::sceau;
    let e = etat().await;
    let j = solo_core::appareil::jumeler(&e.db, "Téléphone").await.unwrap();
    let local = http::routeur(e.clone(), None);
    let reseau = http::routeur_reseau(e.clone(), None);
    let dossier = std::env::temp_dir().join(format!(
        "solo-acces-appareil-{}-{}",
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

    // Le secret, scellé pour une clé de machine (ici une clé de test).
    let machine = p256::SecretKey::random(&mut rand::rngs::OsRng);
    let scelle =
        sceau::sceller_pour(&machine.public_key(), "motdepasse-tres-secret", &sceau::contexte(projet, "TMS_ADMIN")).unwrap();
    let (statut, corps) = appeler_action(
        &reseau,
        "definir_secret_scelle",
        json!({ "projetId": projet, "cle": "TMS_ADMIN", "scelle": scelle }),
        &j.jeton,
        "Mot%20de%20passe%20admin",
    )
    .await;
    assert_eq!(statut, StatusCode::ACCEPTED, "{corps}");

    // Le coffre en clair, lui, ne se propose toujours pas.
    let (statut, _) = appeler_action(
        &reseau,
        "definir_secret",
        json!({ "projetId": projet, "cle": "X", "valeur": "clair" }),
        &j.jeton,
        "Clair",
    )
    .await;
    assert_eq!(statut, StatusCode::BAD_REQUEST);

    let acces = json!({ "projetId": projet, "acces": {
        "nom": "TMS — production", "genre": "web", "adresse": "https://ktl.fasogame.com",
        "champs": { "email admin": "admin@exemple.com" }, "secrets": ["TMS_ADMIN"] } });
    let (statut, corps) =
        appeler_action(&reseau, "ajouter_acces", acces.clone(), &j.jeton, "Nouvel%20acc%C3%A8s").await;
    assert_eq!(statut, StatusCode::ACCEPTED, "{corps}");
    assert!(!dossier.join(".solo/acces.md").exists(), "rien d'écrit avant confirmation");

    // Ce que la file garde ne contient pas le mot de passe.
    let (_, corps) = appeler(&local, "lister_file_commandes", json!({}), MAITRE).await;
    assert!(!corps.contains("motdepasse"), "{corps}");
    let l: Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(l["a_confirmer"], 2);

    // La machine confirme l'accès : il entre dans .solo/acces.md, puis en base.
    let id = l["commandes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["commande"] == "ajouter_acces")
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    let (statut, corps) = appeler(&local, "confirmer_commande", json!({ "id": id }), MAITRE).await;
    assert_eq!(statut, StatusCode::OK, "{corps}");
    let texte = std::fs::read_to_string(dossier.join(".solo/acces.md")).unwrap();
    assert!(texte.contains("https://ktl.fasogame.com") && texte.contains("TMS_ADMIN"), "{texte}");
    assert!(!texte.contains("motdepasse"));
}

//! Test de session **S6** — phase D, tâche d'idéation `archi-id-provenance`.
//!
//! « Faire de la source, du repère d'origine et de la date d'entrée des
//! attributs **ordinaires** de l'élément. Le chemin de fichier survit ainsi
//! comme information utile, sans plus porter aucune identité. »
//!
//! L'avertissement de l'idéation est ce qui se teste vraiment ici : le repère
//! doit rester **opaque et propre à chaque source**, jamais un chemin déguisé.
//! Trois cas le prouvent — une entrée **sans repère**, un repère qui n'a **rien
//! d'un chemin**, et une source que Solo **ne connaissait pas**.

use serde_json::json;

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::provenance::Provenance;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s6_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, chemin: &str) -> i64 {
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Provenance".into(),
            chemin: chemin.into(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn un_element_peut_entrer_sans_aucun_repere() {
    // Le cœur du sujet : une saisie n'a ni fichier ni emplacement. Si le modèle
    // en exigeait un, on réintroduirait la béquille qu'on vient de retirer.
    let db = base().await;
    let p = projet(&db, "/tmp/s6-saisie").await;

    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("prise-de-note"),
        &json!({ "corps": "écrit à la main" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1);
    assert_eq!(elements[0].source, "saisie");
    assert_eq!(elements[0].repere_origine, None, "aucun repère n'est requis");
    assert!(!elements[0].uid.is_empty(), "l'identité, elle, est là");
    db.close().await;
}

#[tokio::test]
async fn le_repere_n_a_pas_a_ressembler_a_un_chemin() {
    // Une ligne de tableur, une URL, un identifiant de message : le cœur ne doit
    // rien en déduire, seulement le rendre tel quel à qui l'a écrit.
    let db = base().await;
    let p = projet(&db, "/tmp/s6-repere").await;

    for (i, repere) in ["B7", "urn:message:42", "  espaces  "].iter().enumerate() {
        projets::ingerer_element(
            &db,
            p,
            "ligne",
            Some(&format!("l{i}")),
            &json!({ "corps": "x" }),
            &Provenance::depuis("tableur", Some((*repere).into())),
        )
        .await
        .unwrap();
    }

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let reperes: Vec<String> = elements
        .iter()
        .filter_map(|e| e.repere_origine.clone())
        .collect();
    for attendu in ["B7", "urn:message:42", "  espaces  "] {
        assert!(
            reperes.iter().any(|r| r == attendu),
            "repère altéré ou perdu : {attendu:?} absent de {reperes:?}"
        );
    }
    db.close().await;
}

#[tokio::test]
async fn une_source_inedite_entre_sans_migration() {
    // La table `ingestion` porte un CHECK fermé — c'est lui qui avait forcé le
    // canal « fichier » à s'enregistrer sous le nom `claude_mcp`. La provenance
    // de l'élément ne doit pas répéter cette erreur.
    let db = base().await;
    let p = projet(&db, "/tmp/s6-inedite").await;

    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("courriel-1"),
        &json!({ "corps": "reçu par courriel" }),
        &Provenance::depuis("courriel", Some("<id@exemple>".into())),
    )
    .await
    .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements[0].source, "courriel");
    db.close().await;
}

#[tokio::test]
async fn un_fichier_laisse_son_chemin_comme_simple_repere() {
    let db = base().await;
    let dossier = std::env::temp_dir().join(format!("solo_s6_f_{}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    let sous = dossier.join(".solo").join("stack");
    std::fs::create_dir_all(&sous).unwrap();
    let fichier = sous.join("technologie.md");
    std::fs::write(&fichier, "::: analyse\n---\ncode: s6\n---\nContenu.\n:::\n").unwrap();

    let p = projet(&db, &dossier.to_string_lossy()).await;
    projets::ingerer_fichier_chemin(&db, p, &fichier.to_string_lossy())
        .await
        .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let racine = &elements[0];
    assert_eq!(racine.source, "fichier");
    let repere = racine.repere_origine.as_deref().unwrap();
    // Information utile, séparateurs normalisés — et rien de plus qu'une info.
    assert!(repere.contains("stack"), "repère inattendu : {repere}");
    assert!(!repere.contains('\\'), "séparateurs non normalisés : {repere}");

    let _ = std::fs::remove_dir_all(&dossier);
    db.close().await;
}

#[tokio::test]
async fn la_provenance_change_mais_l_identite_reste() {
    // La distinction que toute la vague pose : l'identité est immuable, la
    // provenance est un attribut ordinaire. Un élément qui revient par un autre
    // canal reste le même élément.
    let db = base().await;
    let p = projet(&db, "/tmp/s6-mixte").await;

    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("meme-cle"),
        &json!({ "corps": "v1" }),
        &Provenance::depuis("tableur", Some("B7".into())),
    )
    .await
    .unwrap();
    let avant = projets::lister_connaissance(&db, p).await.unwrap();
    let uid_avant = avant[0].uid.clone();
    let entre_le = avant[0].entre_le.clone();

    // Le même élément (même clé, même type) revient, cette fois saisi à la main.
    projets::ingerer_element(
        &db,
        p,
        "note",
        Some("meme-cle"),
        &json!({ "corps": "v2" }),
        &Provenance::saisie(),
    )
    .await
    .unwrap();

    let apres = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(apres.len(), 1, "pas de doublon : c'est le même élément");
    assert_eq!(apres[0].uid, uid_avant, "l'identité ne bouge pas");
    assert_eq!(apres[0].source, "saisie", "la provenance, elle, a suivi");
    assert_eq!(apres[0].repere_origine, None);
    assert_eq!(
        apres[0].entre_le, entre_le,
        "la date d'entrée est celle de la PREMIÈRE entrée"
    );
    assert!(apres[0].valeur.contains("v2"), "la valeur a bien changé");
    db.close().await;
}

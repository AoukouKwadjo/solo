//! Test de session **S52** — phase D, tâche `archi-reponse-fichiers`.
//!
//! « Ajouter « **fichiers** » au vocabulaire des formats de réponse, aux côtés
//! de choix, texte et échelle. Une question peut alors demander des maquettes ou
//! des documents, et **l'envoi emprunte le canal du dialogue déjà existant**. »
//!
//! La dernière phrase dit comment : le fichier est **confié** par la voie de S50
//! (il atterrit dans `.solo/assets/`), et la réponse le **nomme**. Elle ne
//! transporte donc aucun octet — c'est « par référence, jamais par copie »
//! appliqué au dialogue.

use solo_core::asset::{self, NouvelAsset};
use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::sollicitation::{self, NouvelleSollicitation, FORMATS};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s52_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Formats".into(),
            chemin: format!("/tmp/s52-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn demander(
    db: &Db,
    projet_id: i64,
    code: &str,
    format: &str,
    options: &str,
) -> solo_core::error::AppResult<sollicitation::Sollicitation> {
    concept::declarer(
        db,
        &NouveauConcept {
            code: code.into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    sollicitation::poser(
        db,
        projet_id,
        &NouvelleSollicitation {
            concept: code.into(),
            libelle: None,
            proposee: None,
            recette: None,
            groupe: None,
            reportable: true,
            reversible: false,
            format: format.into(),
            options: options.into(),
        },
    )
    .await
}

// ── Le nouveau format ───────────────────────────────────────────────────────

/// **Le test de la session.** Le fichier est confié d'abord ; la réponse le
/// **nomme** ensuite. Ce qui est rangé en mémoire est une référence, jamais des
/// octets.
#[tokio::test]
async fn une_reponse_fichiers_nomme_ce_qui_a_deja_atterri() {
    let db = base().await;
    let p = projet(&db).await;
    asset::confier(
        &db,
        p,
        &NouvelAsset {
            nom: "maquette.png".into(),
            type_mime: "image/png".into(),
            taille: 1024,
            empreinte: "abc".into(),
            source: "fichier".into(),
            dossier: None,
        },
    )
    .await
    .unwrap();

    let demande = demander(&db, p, "maquettes", "fichiers", "").await.unwrap();
    assert_eq!(demande.format, "fichiers");

    let close = sollicitation::repondre(&db, demande.id, "maquette.png")
        .await
        .unwrap();
    assert_eq!(close.statut, sollicitation::REPONDUE);

    // Ce qui est rangé est **la référence**, pas le fichier.
    let en_memoire = memoire::lire(&db, p, "maquettes").await.unwrap().unwrap();
    assert_eq!(en_memoire, "maquette.png");
    assert!(en_memoire.len() < 100, "aucun octet de fichier n'entre en mémoire");
    db.close().await;
}

/// Nommer un fichier qui n'a jamais atterri est **refusé** : sans ça, la réponse
/// serait rangée comme si elle valait les autres, et la question ne serait plus
/// jamais reposée.
#[tokio::test]
async fn nommer_un_fichier_jamais_confie_est_refuse() {
    let db = base().await;
    let p = projet(&db).await;
    let demande = demander(&db, p, "maquettes", "fichiers", "").await.unwrap();

    let erreur = sollicitation::repondre(&db, demande.id, "jamais-envoyee.png")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("n'ont pas été confiés"), "{erreur}");
    assert!(erreur.contains(".solo/assets"), "le message doit dire où ça atterrit");
    assert!(
        erreur.contains("ne transporte jamais les octets"),
        "et pourquoi c'est dans cet ordre : {erreur}"
    );

    // La demande reste ouverte : rien n'a été rangé.
    let encore = sollicitation::obtenir(&db, demande.id).await.unwrap().unwrap();
    assert_eq!(encore.statut, sollicitation::OUVERTE);
    db.close().await;
}

/// Plusieurs fichiers d'un coup — « des maquettes », au pluriel.
#[tokio::test]
async fn une_reponse_peut_nommer_plusieurs_fichiers() {
    let db = base().await;
    let p = projet(&db).await;
    for nom in ["accueil.png", "detail.png"] {
        asset::confier(
            &db,
            p,
            &NouvelAsset {
                nom: nom.into(),
                type_mime: "image/png".into(),
                taille: 10,
                empreinte: nom.into(),
                source: "fichier".into(),
                dossier: None,
            },
        )
        .await
        .unwrap();
    }
    let demande = demander(&db, p, "maquettes", "fichiers", "").await.unwrap();
    sollicitation::repondre(&db, demande.id, "accueil.png|detail.png")
        .await
        .unwrap();

    // Un seul manquant suffit à refuser tout le lot.
    let seconde = demander(&db, p, "autres-maquettes", "fichiers", "").await.unwrap();
    let erreur = sollicitation::repondre(&db, seconde.id, "accueil.png|absente.png")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("absente.png"), "{erreur}");
    assert!(!erreur.contains("accueil.png"), "seul le manquant est nommé : {erreur}");
    db.close().await;
}

// ── Les formats voisins, qui n'étaient pas vérifiés non plus ────────────────

/// Le défaut ne change pas : les demandes écrites avant S52 attendent du texte
/// et acceptent ce qu'elles acceptaient.
#[tokio::test]
async fn le_defaut_reste_le_texte() {
    let db = base().await;
    let p = projet(&db).await;
    let demande = demander(&db, p, "port-dev", "texte", "").await.unwrap();
    assert_eq!(demande.format, "texte");
    sollicitation::repondre(&db, demande.id, "8080").await.unwrap();
    assert_eq!(
        memoire::lire(&db, p, "port-dev").await.unwrap().unwrap(),
        "8080"
    );
    db.close().await;
}

/// « Une échelle relue comme du texte accepterait *à peu près sept*. »
#[tokio::test]
async fn une_echelle_ne_se_lit_pas_comme_du_texte() {
    let db = base().await;
    let p = projet(&db).await;
    let d = demander(&db, p, "confiance", "echelle", "").await.unwrap();

    assert!(sollicitation::repondre(&db, d.id, "à peu près sept").await.is_err());
    assert!(sollicitation::repondre(&db, d.id, "11").await.is_err());
    sollicitation::repondre(&db, d.id, "7").await.unwrap();
    db.close().await;
}

/// Un choix hors liste serait rangé en mémoire comme s'il valait les autres.
#[tokio::test]
async fn un_choix_hors_liste_est_refuse() {
    let db = base().await;
    let p = projet(&db).await;
    let d = demander(&db, p, "base-de-donnees", "choix", "sqlite|postgres")
        .await
        .unwrap();

    let erreur = sollicitation::repondre(&db, d.id, "mongodb")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("options déclarées"), "{erreur}");
    sollicitation::repondre(&db, d.id, "postgres").await.unwrap();
    db.close().await;
}

// ── Le vocabulaire est fermé, et vérifié à la pose ──────────────────────────

/// **À la pose, pas à la réponse.** Découvrir qu'une question était impossible à
/// répondre au moment où quelqu'un y répond, ce serait avoir dérangé pour rien.
#[tokio::test]
async fn un_format_se_verifie_a_la_pose() {
    let db = base().await;
    let p = projet(&db).await;

    let erreur = demander(&db, p, "quelque-chose", "vocal", "")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("format de réponse inconnu"), "{erreur}");
    assert!(erreur.contains("fichiers"), "le refus doit lister ce qui existe");
    assert!(
        erreur.contains("vérifier la réponse"),
        "et dire pourquoi le vocabulaire est fermé : {erreur}"
    );

    // Un choix sans options est refusé pour la même raison.
    let erreur = demander(&db, p, "autre-chose", "choix", "")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("entre quoi choisir"), "{erreur}");
    db.close().await;
}

/// Cinq formats, chacun avec sa description, et un seul qui attend des fichiers.
#[test]
fn le_vocabulaire_est_ferme_et_sans_doublon() {
    let mut vus = std::collections::BTreeSet::new();
    for f in FORMATS {
        assert!(vus.insert(f.code), "« {} » déclaré deux fois", f.code);
        assert!(!f.description.trim().is_empty(), "« {} » sans description", f.code);
    }
    assert_eq!(FORMATS.len(), 5);
    assert_eq!(
        FORMATS.iter().filter(|f| f.attend_fichiers).count(),
        1,
        "un seul format attend des fichiers"
    );
    assert!(sollicitation::format("vocal").is_none());

    // Le vocabulaire vit dans le code, pas en base : aucun registre ne le porte.
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sollicitation.rs"),
    )
    .unwrap();
    assert!(source.contains("pub const FORMATS: &[Format]"));
    assert!(
        !source.contains("REGISTRE_FORMAT"),
        "un format déclaré en base serait un format que personne ne sait vérifier"
    );
}

// ── Ce que le nouveau format a corrigé ailleurs ─────────────────────────────

/// La question de divergence (S44) demandait « choisis celui qui fait foi » en
/// texte libre : une réponse pouvait nommer un magasin qui n'existe pas. Elle
/// est devenue un **choix** entre les deux magasins nommés.
#[tokio::test]
async fn la_question_de_divergence_est_devenue_un_choix() {
    let db = base().await;
    let p = projet(&db).await;
    solo_core::socle::amorcer(&db).await.unwrap();

    let a = {
        let mut h = solo_core::horloge::Horloge::nouvelle();
        h.noter("A", 5);
        h.noter("B", 1);
        h
    };
    let b = {
        let mut h = solo_core::horloge::Horloge::nouvelle();
        h.noter("A", 3);
        h.noter("B", 4);
        h
    };
    let verdict = solo_core::horloge::comparer(&a, &b);
    let posee = solo_core::divergence::poser(&db, p, "A", "B", &verdict)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(posee.sollicitation.format, "choix");
    assert_eq!(posee.sollicitation.options, "A|B");
    assert!(
        solo_core::divergence::trancher(&db, posee.sollicitation.id, "C")
            .await
            .is_err(),
        "un magasin qui n'est pas en cause ne peut pas être retenu"
    );
    solo_core::divergence::trancher(&db, posee.sollicitation.id, "A")
        .await
        .unwrap();
    db.close().await;
}

//! Test de session **S31** — phase D, tâche `archi-etats-restitution`.
//!
//! « Exposer explicitement, avec chaque élément rendu, son état parmi **sept
//! valeurs exhaustives**, accompagné de sa provenance. **Aucun état ne se
//! recalcule en aval** : si une vue déduit qu'une valeur est périmée, la
//! frontière est franchie. »
//!
//! L'attendu du how-how : *« aucune vue ne redéduit un état »*. Ce fichier
//! démontre les sept, un par un, sur des situations réelles — parce qu'un état
//! qu'on ne sait pas produire volontairement est un état que personne ne verra
//! jamais.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, NouveauFournisseur};
use solo_core::fraicheur::{self, NouvelleValidite};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};
use solo_core::restitution::{
    self, ABSENT_NON_RESOLVABLE, ABSENT_RESOLVABLE, DERIVE, EN_COURS, ETATS,
    PARTIELLEMENT_OBTENU, PRESENT_FRAIS, PRESENT_PERIME,
};
use solo_core::sollicitation::{self, NouvelleSollicitation};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s31_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "États".into(),
            chemin: format!("/tmp/s31-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn declarer(db: &Db, codes: &[&str]) {
    for code in codes {
        concept::declarer(
            db,
            &NouveauConcept {
                code: (*code).into(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
    }
}

async fn voie(db: &Db, concept: &str, genre: &str, cible: Option<&str>) {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: genre.into(),
            cible: cible.map(str::to_string),
            cout_machine: 1,
            cout_attention: 0,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();
}

async fn etat_de(db: &Db, p: i64, concept: &str) -> restitution::EtatIngredient {
    restitution::etat(db, p, concept).await.unwrap()
}

// ── Les sept états, un par un ───────────────────────────────────────────────

#[tokio::test]
async fn present_frais_une_valeur_donnee_et_encore_valable() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["cible"]).await;
    memoire::noter(&db, p, "cible", "\"x\"", "saisie").await.unwrap();

    let e = etat_de(&db, p, "cible").await;
    assert_eq!(e.etat, PRESENT_FRAIS);
    assert_eq!(e.provenance.as_deref(), Some("saisie"));
    db.close().await;
}

#[tokio::test]
async fn present_perime_la_valeur_est_la_mais_ne_compte_plus() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["etat-git"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "etat-git".into(),
            duree_secondes: Some(60),
            relative_a: None,
        },
    )
    .await
    .unwrap();
    memoire::noter(&db, p, "etat-git", "\"propre\"", "saisie").await.unwrap();
    sqlx::query(
        "UPDATE memoire SET maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now','-600 seconds') \
         WHERE projet_id = ? AND concept = 'etat-git'",
    )
    .bind(p)
    .execute(&db)
    .await
    .unwrap();

    let e = etat_de(&db, p, "etat-git").await;
    assert_eq!(e.etat, PRESENT_PERIME);
    // La raison vient du cœur : la vue n'a rien à déduire.
    assert!(e.detail.contains("60 seconde"), "{}", e.detail);
    db.close().await;
}

/// **Dérivé** : obtenu par un travail, pas donné. Savoir qu'une valeur a été
/// calculée plutôt que fournie change ce qu'on en fait — la refaire coûte, la
/// redemander ne coûte pas la même chose.
#[tokio::test]
async fn derive_une_valeur_obtenue_par_un_travail() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["script", "calculee", "demandee"]).await;
    memoire::noter(&db, p, "script", "\"...\"", "recette").await.unwrap();
    memoire::noter(&db, p, "calculee", "\"42\"", "calcul").await.unwrap();
    memoire::noter(&db, p, "demandee", "\"x\"", "question").await.unwrap();

    assert_eq!(etat_de(&db, p, "script").await.etat, DERIVE);
    assert_eq!(etat_de(&db, p, "calculee").await.etat, DERIVE);
    // Donnée par quelqu'un : présente, mais pas dérivée.
    assert_eq!(etat_de(&db, p, "demandee").await.etat, PRESENT_FRAIS);
    db.close().await;
}

#[tokio::test]
async fn en_cours_quelqu_un_est_deja_en_train_de_l_obtenir() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["commande"]).await;
    voie(&db, "commande", "question", None).await;
    sollicitation::poser(
        &db,
        p,
        &NouvelleSollicitation {
            concept: "commande".into(),
            libelle: None,
            proposee: None,
            recette: None,
            groupe: None,
            reportable: true,
            reversible: false,
            format: "texte".into(),
            options: String::new(),
        },
    )
    .await
    .unwrap();

    let e = etat_de(&db, p, "commande").await;
    assert_eq!(e.etat, EN_COURS, "redemander serait du bruit");
    db.close().await;
}

/// **Partiellement obtenu** : une recette le produit, et elle a déjà une partie
/// de ce qu'il lui faut. C'est l'un des trois états qui n'existaient nulle part.
#[tokio::test]
async fn partiellement_obtenu_la_recette_a_deja_une_partie() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["a", "b", "produit"]).await;
    recette::declarer(
        &db,
        &NouvelleRecette {
            code: "fabriquer".into(),
            libelle: None,
            description: None,
            produit: "produit".into(),
            ingredients: vec![
                Ingredient {
                    concept: "a".into(),
                    requis: true,
                    ordre: 1,
                },
                Ingredient {
                    concept: "b".into(),
                    requis: true,
                    ordre: 2,
                },
            ],
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
    voie(&db, "produit", "recette", Some("fabriquer")).await;

    // Rien d'acquis : la recette peut le livrer, mais elle n'a rien commencé.
    assert_eq!(etat_de(&db, p, "produit").await.etat, ABSENT_RESOLVABLE);

    // Un ingrédient sur deux : partiellement obtenu.
    memoire::noter(&db, p, "a", "\"x\"", "saisie").await.unwrap();
    let e = etat_de(&db, p, "produit").await;
    assert_eq!(e.etat, PARTIELLEMENT_OBTENU);
    assert!(e.detail.contains("il lui manque b"), "{}", e.detail);
    db.close().await;
}

#[tokio::test]
async fn absent_resolvable_personne_ne_l_a_mais_une_voie_existe() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["port"]).await;
    voie(&db, "port", "calcul", None).await;

    let e = etat_de(&db, p, "port").await;
    assert_eq!(e.etat, ABSENT_RESOLVABLE);
    assert_eq!(e.provenance.as_deref(), Some("calcul"));
    // Le coût est dit : c'est ce qui permet de décider sans rouvrir la table.
    assert!(e.detail.contains("machine"), "{}", e.detail);
    db.close().await;
}

/// **L'impasse** — le seul état qui appelle une instruction (`archi-prompt`).
#[tokio::test]
async fn absent_non_resolvable_personne_ne_sait_le_livrer() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["convention"]).await;

    let e = etat_de(&db, p, "convention").await;
    assert_eq!(e.etat, ABSENT_NON_RESOLVABLE);
    assert_eq!(e.provenance, None);
    db.close().await;
}

// ── Exhaustif et exclusif ───────────────────────────────────────────────────

/// Sept états, tout concept en a **un et un seul**. C'est ce qui autorise une
/// vue à faire un `match` sans cas par défaut.
#[tokio::test]
async fn tout_concept_a_exactement_un_des_sept_etats() {
    let db = base().await;
    let p = projet(&db).await;
    solo_core::socle::amorcer(&db).await.unwrap();
    memoire::noter(&db, p, "chemin-projet", "\"C:/x\"", "scan").await.unwrap();

    let etats = restitution::etats_projet(&db, p).await.unwrap();
    assert!(etats.len() >= 10, "tous les concepts du socle");
    for e in &etats {
        assert!(
            ETATS.contains(&e.etat.as_str()),
            "état hors des sept : {} pour {}",
            e.etat,
            e.concept
        );
        assert!(!e.detail.is_empty(), "un état sans raison finit contesté");
    }
    db.close().await;
}

/// L'ordre de résolution **est** la définition : périmé l'emporte sur dérivé,
/// qui l'emporte sur présent. Sans ordre, deux états seraient vrais à la fois.
#[tokio::test]
async fn perime_l_emporte_sur_derive() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["script"]).await;
    fraicheur::declarer(
        &db,
        &NouvelleValidite {
            concept: "script".into(),
            duree_secondes: Some(30),
            relative_a: None,
        },
    )
    .await
    .unwrap();
    // Valeur dérivée **et** périmée : c'est « périmé » qui compte, parce que
    // c'est ce qui change ce qu'il faut faire.
    memoire::noter(&db, p, "script", "\"...\"", "recette").await.unwrap();
    sqlx::query(
        "UPDATE memoire SET maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now','-600 seconds') \
         WHERE projet_id = ? AND concept = 'script'",
    )
    .bind(p)
    .execute(&db)
    .await
    .unwrap();

    let e = etat_de(&db, p, "script").await;
    assert_eq!(e.etat, PRESENT_PERIME);
    // …et la provenance reste dite : on sait que c'est une valeur dérivée.
    assert_eq!(e.provenance.as_deref(), Some("recette"));
    db.close().await;
}

/// Les états d'une recette se publient d'un coup, dans l'ordre de ses
/// ingrédients : une vue n'a ni à les chercher ni à les trier.
#[tokio::test]
async fn les_etats_d_une_recette_se_publient_ensemble() {
    let db = base().await;
    let p = projet(&db).await;
    solo_core::socle::amorcer(&db).await.unwrap();
    memoire::noter(&db, p, "chemin-projet", "\"C:/x\"", "scan").await.unwrap();

    let etats = restitution::etats_recette(&db, p, "preparer-lancement")
        .await
        .unwrap();
    assert_eq!(etats.len(), 3);
    assert_eq!(etats[0].concept, "chemin-projet");
    assert_eq!(etats[0].etat, PRESENT_FRAIS);
    assert_eq!(etats[1].etat, ABSENT_RESOLVABLE);
    db.close().await;
}

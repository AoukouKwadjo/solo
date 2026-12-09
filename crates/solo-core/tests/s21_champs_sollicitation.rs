//! Test de session **S21** — phase D, tâche `archi-champs-sollicitation`.
//!
//! « Ajouter aux déclarations quatre drapeaux déterministes — reportable,
//! regroupable, moment opportun, réversible — et **conserver les refus**. « Pas
//! maintenant » cesse d'être un échec, plusieurs manques d'une même recette ne
//! produisent qu'une demande, le réversible se propose là où le définitif se
//! confirme, et la même question ne revient pas après un refus. »
//!
//! Quatre drapeaux, quatre effets **constatables**. C'est ce qui les distingue
//! d'une politique : chacun se lit dans la déclaration et se voit dans le
//! résultat, sans qu'aucun jugement n'intervienne.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};
use solo_core::sollicitation;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s21_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Drapeaux".into(),
            chemin: format!("/tmp/s21-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

/// Une voie « question » avec ses quatre drapeaux déclarés.
#[allow(clippy::too_many_arguments)]
async fn question(
    db: &Db,
    concept: &str,
    reportable: bool,
    regroupable: bool,
    moment_opportun: Option<Moment>,
    reversible: bool,
) {
    concept::declarer(
        db,
        &NouveauConcept {
            code: concept.into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: "question".into(),
            cible: None,
            cout_machine: 0,
            cout_attention: 1,
            reportable,
            regroupable,
            moment_opportun,
            reversible,
        },
    )
    .await
    .unwrap();
}

/// Une recette qui exige les concepts donnés, tous requis.
async fn recette_exigeant(db: &Db, concepts: &[&str]) {
    concept::declarer(
        db,
        &NouveauConcept {
            code: "produit-final".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    recette::declarer(
        db,
        &NouvelleRecette {
            code: "recette-test".into(),
            libelle: None,
            description: None,
            produit: "produit-final".into(),
            ingredients: concepts
                .iter()
                .enumerate()
                .map(|(i, c)| Ingredient {
                    concept: (*c).into(),
                    requis: true,
                    ordre: i as i64 + 1,
                })
                .collect(),
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
}

async fn preparer(db: &Db, p: i64, moment: Moment) -> Vec<sollicitation::Sollicitation> {
    let plan = fournisseur::plan(db, p, "recette-test", moment).await.unwrap();
    sollicitation::depuis_plan(db, p, &plan).await.unwrap()
}

// ── Drapeau 1 : regroupable ─────────────────────────────────────────────────

/// « Plusieurs manques d'une même recette ne produisent qu'une demande. »
#[tokio::test]
async fn trois_manques_regroupables_font_une_seule_demande() {
    let db = base().await;
    let p = projet(&db).await;
    for c in ["a", "b", "c"] {
        question(&db, c, true, true, None, false).await;
    }
    recette_exigeant(&db, &["a", "b", "c"]).await;

    let posees = preparer(&db, p, Moment::Repos).await;
    assert_eq!(posees.len(), 3, "trois questions…");
    let groupes: std::collections::HashSet<&str> =
        posees.iter().filter_map(|s| s.groupe.as_deref()).collect();
    assert_eq!(groupes.len(), 1, "…mais une seule demande");

    // Et on peut les récupérer ensemble pour les présenter d'un bloc.
    let ensemble = sollicitation::groupe(&db, p, posees[0].groupe.as_deref().unwrap())
        .await
        .unwrap();
    assert_eq!(ensemble.len(), 3);
    db.close().await;
}

/// Une question déclarée non regroupable voyage seule : certaines demandes ne
/// se noient pas dans un lot sans perdre leur sens.
#[tokio::test]
async fn une_question_non_regroupable_reste_seule() {
    let db = base().await;
    let p = projet(&db).await;
    question(&db, "a", true, true, None, false).await;
    question(&db, "b", true, false, None, false).await; // non regroupable
    recette_exigeant(&db, &["a", "b"]).await;

    let posees = preparer(&db, p, Moment::Repos).await;
    let groupe_a = posees.iter().find(|s| s.concept == "a").unwrap().groupe.clone();
    let groupe_b = posees.iter().find(|s| s.concept == "b").unwrap().groupe.clone();
    assert_ne!(groupe_a, groupe_b);
    db.close().await;
}

// ── Drapeau 2 : moment opportun ─────────────────────────────────────────────

#[tokio::test]
async fn une_question_hors_de_son_moment_ne_se_pose_pas() {
    let db = base().await;
    let p = projet(&db).await;
    // Ne se demande qu'au repos : pendant une exécution, on se tait.
    question(&db, "a", true, true, Some(Moment::Repos), false).await;
    recette_exigeant(&db, &["a"]).await;

    assert!(preparer(&db, p, Moment::Execution).await.is_empty());
    assert_eq!(preparer(&db, p, Moment::Repos).await.len(), 1);
    db.close().await;
}

#[tokio::test]
async fn sans_moment_declare_la_question_vaut_partout() {
    let db = base().await;
    let p = projet(&db).await;
    question(&db, "a", true, true, None, false).await;
    recette_exigeant(&db, &["a"]).await;

    assert_eq!(preparer(&db, p, Moment::Execution).await.len(), 1);
    db.close().await;
}

// ── Drapeau 3 : reportable ──────────────────────────────────────────────────

/// « Pas maintenant » cesse d'être un échec… quand c'est permis.
#[tokio::test]
async fn une_demande_non_reportable_refuse_le_pas_maintenant() {
    let db = base().await;
    let p = projet(&db).await;
    question(&db, "a", false, true, None, false).await; // non reportable
    recette_exigeant(&db, &["a"]).await;

    let demande = preparer(&db, p, Moment::Repos).await.remove(0);
    assert_eq!(demande.reportable, 0, "le drapeau doit traverser");

    let erreur = sollicitation::refuser(&db, demande.id)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("pas reportable"), "{erreur}");
    // La demande reste ouverte : un drapeau qui ne contraint rien serait décoratif.
    assert_eq!(
        sollicitation::obtenir(&db, demande.id).await.unwrap().unwrap().statut,
        sollicitation::OUVERTE
    );
    db.close().await;
}

// ── Drapeau 4 : réversible ──────────────────────────────────────────────────

#[tokio::test]
async fn le_caractere_reversible_traverse_jusqu_a_la_demande() {
    let db = base().await;
    let p = projet(&db).await;
    question(&db, "a", true, true, None, true).await; // réversible
    question(&db, "b", true, true, None, false).await; // définitif
    recette_exigeant(&db, &["a", "b"]).await;

    let posees = preparer(&db, p, Moment::Repos).await;
    // Le réversible se **propose**, le définitif se **confirme** : celui qui
    // affiche doit pouvoir faire la différence sans deviner.
    assert_eq!(posees.iter().find(|s| s.concept == "a").unwrap().reversible, 1);
    assert_eq!(posees.iter().find(|s| s.concept == "b").unwrap().reversible, 0);
    db.close().await;
}

// ── Conserver les refus ─────────────────────────────────────────────────────

/// **Le défaut que cette session corrige.** Avant elle, refuser puis réafficher
/// reposait la question : « pas maintenant » ne servait à rien.
#[tokio::test]
async fn une_question_refusee_n_est_pas_reposee() {
    let db = base().await;
    let p = projet(&db).await;
    question(&db, "a", true, true, None, false).await;
    recette_exigeant(&db, &["a"]).await;

    let demande = preparer(&db, p, Moment::Repos).await.remove(0);
    sollicitation::refuser(&db, demande.id).await.unwrap();

    for _ in 0..3 {
        assert!(
            preparer(&db, p, Moment::Repos).await.is_empty(),
            "un refus doit être respecté"
        );
    }
    assert!(sollicitation::lister(&db, p, Some(sollicitation::OUVERTE))
        .await
        .unwrap()
        .is_empty());
    db.close().await;
}

/// …mais un refus n'est pas une condamnation : on rouvre, par un geste
/// **explicite**, jamais par le prochain affichage.
#[tokio::test]
async fn un_refus_se_rouvre_a_la_demande() {
    let db = base().await;
    let p = projet(&db).await;
    question(&db, "a", true, true, None, false).await;
    recette_exigeant(&db, &["a"]).await;

    let demande = preparer(&db, p, Moment::Repos).await.remove(0);
    sollicitation::refuser(&db, demande.id).await.unwrap();

    let rouverte = sollicitation::rouvrir(&db, demande.id).await.unwrap();
    assert_eq!(rouverte.statut, sollicitation::OUVERTE);
    // Rouvrir ne duplique pas : c'est la même demande, avec son historique.
    assert_eq!(sollicitation::lister(&db, p, None).await.unwrap().len(), 1);
    db.close().await;
}

#[tokio::test]
async fn une_demande_repondue_ne_se_rouvre_pas() {
    let db = base().await;
    let p = projet(&db).await;
    question(&db, "a", true, true, None, false).await;
    recette_exigeant(&db, &["a"]).await;

    let demande = preparer(&db, p, Moment::Repos).await.remove(0);
    sollicitation::repondre(&db, demande.id, "\"oui\"").await.unwrap();

    // Rouvrir une question déjà répondue laisserait deux vérités : la valeur en
    // mémoire et la question ouverte. On renvoie vers le bon geste.
    let erreur = sollicitation::rouvrir(&db, demande.id)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("oublie la valeur"), "{erreur}");
    db.close().await;
}

// ── Les défauts ne présument de rien ────────────────────────────────────────

#[tokio::test]
async fn les_valeurs_par_defaut_sont_les_moins_presomptueuses() {
    let db = base().await;
    concept::declarer(
        &db,
        &NouveauConcept {
            code: "a".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();

    // Une déclaration venue du client sans les drapeaux : reporter et regrouper
    // sont permis, tout moment convient, et rien n'est supposé réversible.
    let brut = serde_json::json!({
        "concept": "a", "genre": "question", "cout_machine": 0, "cout_attention": 1
    });
    let nouveau: NouveauFournisseur = serde_json::from_value(brut).unwrap();
    let voie = fournisseur::declarer(&db, &nouveau).await.unwrap();

    assert_eq!(voie.reportable, 1);
    assert_eq!(voie.regroupable, 1);
    assert_eq!(voie.moment_opportun, None);
    assert_eq!(voie.reversible, 0);
    db.close().await;
}

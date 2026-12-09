//! Test de session **S64** — idéation `intrafassage`, tâche
//! `intra-resolution-gardee`.
//!
//! « Résoudre le contexte global **une fois** et conserver le résultat ; ne
//! recalculer que le contexte local, à l'ouverture d'un projet ; n'instancier
//! que des feuilles lorsque la sélection change. »
//!
//! Critère de sortie du thème Contextes : **aucune résolution de graphe payée à
//! l'affichage**.

use solo_core::db::{self, Db};
use solo_core::graphe;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::densite::Cran;
use solo_core::resolution::{self, Vitesse};
use solo_core::selection::Selection;
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s64_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let db = db::connect(&dossier.join("solo.db")).await.unwrap();
    registre::definir(
        &db,
        &NouvelleEntree {
            registre: sujet::REGISTRE_GENRE.into(),
            code: "bloc".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    db
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Garde".into(),
            chemin: format!("/tmp/s64p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn suj(db: &Db, code: &str) {
    sujet::declarer(
        db,
        &NouveauSujet {
            genre: "bloc".into(),
            code: code.into(),
            libelle: code.into(),
            description: String::new(),
        },
    )
    .await
    .unwrap();
}

async fn v(db: &Db, sujet_code: &str, cible: &str, rendu: i64, attention: i64) -> String {
    vue::declarer(
        db,
        &NouvelleVue {
            sujet_code: sujet_code.into(),
            genre: "visualisation".into(),
            cible: cible.into(),
            cout_rendu: rendu,
            cout_attention: attention,
            projet_id: None,
            capacite_requise: None,
            moment_opportun: None,
            condition_opportune: None,
            sujet_opportun: None,
            synthese: false,
            cible_brut: None,
            cran: None,
        },
    )
    .await
    .unwrap()
    .uid
}

async fn ecran(db: &Db) -> i64 {
    let p = projet(db).await;
    for code in ["bord", "a", "b"] {
        suj(db, code).await;
    }
    let bord = v(db, "bord", "grille", 1, 1).await;
    v(db, "a", "va", 1, 1).await;
    v(db, "b", "vb", 1, 1).await;
    graphe::composer_de(db, &bord, "a", 0, true).await.unwrap();
    graphe::composer_de(db, &bord, "b", 1, true).await.unwrap();
    p
}

/// **Le critère de sortie du thème** : la deuxième résolution ne recalcule rien.
#[tokio::test]
async fn la_deuxieme_resolution_ne_recalcule_rien() {
    let db = base().await;
    let p = ecran(&db).await;

    let premiere = resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap();
    assert!(premiere.recalcule, "la première fois, il faut bien calculer");

    for _ in 0..5 {
        let suivante = resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
            .await
            .unwrap();
        assert!(
            !suivante.recalcule,
            "aucune résolution de graphe ne doit être payée à l'affichage"
        );
        assert_eq!(
            suivante.arbre.unwrap().cibles(),
            premiere.arbre.as_ref().unwrap().cibles(),
            "et l'arbre gardé doit être le même"
        );
    }
}

/// **La troisième vitesse est gratuite.** Un changement de sélection ne repaie
/// aucune résolution.
///
/// C'est un cadeau de `intra-selection-etanche` : la topologie ne dépendant pas
/// de la sélection, **un seul arbre sert toutes les sélections**. La clé de
/// garde ne porte donc aucun critère.
#[tokio::test]
async fn changer_de_selection_ne_repaie_aucune_resolution() {
    let db = base().await;
    let p = ecran(&db).await;

    resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap();

    for (clef, valeur) in [
        ("branche", "main"),
        ("branche", "feature/x"),
        ("auteur", "raphael"),
        ("depuis", "2026-09-01"),
    ] {
        let gardee = resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
            .await
            .unwrap();
        assert!(!gardee.recalcule, "la sélection n'entre pas dans la clé");

        let mut sel = Selection::aucune();
        sel.poser(clef, valeur).unwrap();
        let instancie = gardee.arbre.unwrap().instancier(&sel);
        assert_eq!(
            instancie.morceaux[0].selection.as_ref().unwrap().valeur(clef),
            Some(valeur),
            "et l'instanciation, elle, est bien appliquée"
        );
    }
}

/// **Une déclaration change l'empreinte, donc l'arbre est refait.**
///
/// L'invalidation n'est pas une durée : elle suit ce dont l'arbre dépend. C'est
/// la discipline de S30 — la fraîcheur se déclare relative, pas en secondes.
#[tokio::test]
async fn declarer_une_vue_invalide_la_garde() {
    let db = base().await;
    let p = ecran(&db).await;

    resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap();
    assert!(
        !resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
            .await
            .unwrap()
            .recalcule
    );

    // Une vue moins chère apparaît : l'arbre gardé est périmé.
    v(&db, "bord", "grille-legere", 0, 0).await;

    let apres = resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
        .await
        .unwrap();
    assert!(apres.recalcule, "une déclaration nouvelle doit périmer la garde");
    assert_eq!(
        apres.arbre.unwrap().vue.cible,
        "grille-legere",
        "et le nouvel arbre doit tenir compte de la déclaration"
    );
}

/// **La deuxième vitesse** : l'ouverture d'un projet oublie son local, et
/// seulement le sien.
#[tokio::test]
async fn ouvrir_un_projet_oublie_son_local_et_pas_celui_des_autres() {
    let db = base().await;
    let a = ecran(&db).await;
    let b = projet(&db).await;

    resolution::resoudre_garde(&db, a, "bord", Moment::CoupDOeil, &[]).await.unwrap();
    resolution::resoudre_garde(&db, b, "bord", Moment::CoupDOeil, &[]).await.unwrap();

    let oubliees = resolution::ouvrir_projet(&db, a).await.unwrap();
    assert_eq!(oubliees, 1, "une seule entrée oubliée : celle du projet ouvert");

    assert!(
        resolution::resoudre_garde(&db, a, "bord", Moment::CoupDOeil, &[])
            .await
            .unwrap()
            .recalcule,
        "le projet ouvert refait son local"
    );
    assert!(
        !resolution::resoudre_garde(&db, b, "bord", Moment::CoupDOeil, &[])
            .await
            .unwrap()
            .recalcule,
        "l'autre projet garde le sien"
    );
}

/// Le moment et les capacités **font partie de la clé** — ils changent l'arbre.
///
/// La sélection, non. C'est toute la distinction du module, et elle se lit dans
/// une seule fonction.
#[tokio::test]
async fn le_moment_et_les_capacites_font_partie_de_la_cle() {
    let db = base().await;
    let p = ecran(&db).await;

    resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[]).await.unwrap();

    assert!(
        resolution::resoudre_garde(&db, p, "bord", Moment::Examen, &[])
            .await
            .unwrap()
            .recalcule,
        "un autre moment peut retenir une autre branche"
    );
    assert!(
        resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &["svg".into()])
            .await
            .unwrap()
            .recalcule,
        "d'autres capacités peuvent rendre d'autres vues accessibles"
    );
}

/// Les capacités sont **triées** dans la clé : deux clients qui annoncent les
/// mêmes capacités dans un ordre différent partagent la même garde.
///
/// Sans ce tri, la garde se dédoublerait sans que rien ne le signale — et le
/// gain se dissoudrait en silence.
#[test]
fn l_ordre_des_capacites_ne_dedouble_pas_la_garde() {
    let a = resolution::cle_sujet(
        1,
        "bord",
        Moment::CoupDOeil,
        &["svg".into(), "graphe".into()],
        Cran::Plein,
    );
    let b = resolution::cle_sujet(
        1,
        "bord",
        Moment::CoupDOeil,
        &["graphe".into(), "svg".into()],
        Cran::Plein,
    );
    assert_eq!(a, b);
}

/// **Test structurel** — la clé ne porte aucune sélection.
///
/// C'est la propriété dont dépend toute la troisième vitesse. Si un critère
/// entrait dans la clé, chaque changement de filtre repaierait une résolution,
/// et la tâche perdrait son objet sans qu'aucun test fonctionnel ne rougisse.
#[test]
fn la_cle_ne_porte_aucune_selection() {
    let source = include_str!("../src/resolution.rs");
    let cle: String = source
        .lines()
        .skip_while(|l| !l.contains("pub fn cle_sujet"))
        .take_while(|l| !l.contains("pub async fn empreinte"))
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    for critere in ["selection", "Selection", "criteres", "empreinte()"] {
        assert!(
            !cle.contains(critere),
            "`{critere}` dans la clé : chaque changement de filtre repaierait une \
             résolution, et la troisième vitesse disparaîtrait en silence"
        );
    }
}

/// Un arbre illisible se traite comme une garde absente, jamais comme une panne.
///
/// Le mode d'échec inverse serait le pire possible : une amélioration de
/// performance qui empêche l'application de démarrer après un changement de
/// schéma.
#[tokio::test]
async fn un_arbre_illisible_est_traite_comme_absent() {
    let db = base().await;
    let p = ecran(&db).await;
    let cle = resolution::cle_sujet(p, "bord", Moment::CoupDOeil, &[], Cran::Plein);
    let empreinte = resolution::empreinte(&db, p).await.unwrap();

    sqlx::query("INSERT INTO resolution (vitesse, cle, arbre, empreinte) VALUES (?, ?, ?, ?)")
        .bind("local")
        .bind(&cle)
        .bind("{ ceci n'est pas du JSON }")
        .bind(&empreinte)
        .execute(&db)
        .await
        .unwrap();

    assert!(
        resolution::retrouver(&db, Vitesse::Local, &cle, &empreinte)
            .await
            .unwrap()
            .is_none(),
        "un arbre illisible ne doit pas faire échouer la lecture"
    );
    assert!(
        resolution::resoudre_garde(&db, p, "bord", Moment::CoupDOeil, &[])
            .await
            .unwrap()
            .arbre
            .is_some(),
        "et la résolution doit repartir normalement"
    );
}

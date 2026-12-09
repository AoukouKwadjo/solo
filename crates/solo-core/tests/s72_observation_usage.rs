//! Test de session **S72** — idéation `intrafassage`, tâches
//! `intra-observation-usage` et `intra-vue-mesure`.
//!
//! « Compter, pour chaque module, page et composant : ouvert, retenu,
//! abandonné. Trois compteurs par déclaration, incrémentés — **jamais une ligne
//! par affichage**. »
//!
//! « Ce qui rend une vue bonne n'est pas qu'elle s'affiche, c'est qu'on la
//! garde. »

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::usage::{self, Issue, OBSERVATIONS_MIN};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s72_db_{}_{n}_{}",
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
    sujet::declarer(
        &db,
        &NouveauSujet {
            genre: "bloc".into(),
            code: "stack".into(),
            libelle: "Stack".into(),
            description: String::new(),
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
            nom: "Usage".into(),
            chemin: format!("/tmp/s72p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn v(db: &Db, genre: &str, cible: &str, rendu: i64, attention: i64) -> String {
    vue::declarer(
        db,
        &NouvelleVue {
            sujet_code: "stack".into(),
            genre: genre.into(),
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

/* ── intra-observation-usage ─────────────────────────────────────────────── */

/// **Jamais une ligne par affichage.** Cent ouvertures, une ligne.
#[tokio::test]
async fn cent_ouvertures_font_une_ligne() {
    let db = base().await;
    let p = projet(&db).await;
    for _ in 0..100 {
        usage::noter(&db, usage::MODULE, "git", Some(p), Issue::Ouvert).await.unwrap();
    }
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM usage WHERE niveau = 'module'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(n, 2, "une ligne pour le projet, une pour la portée globale — pas cent");

    let u = usage::lire(&db, usage::MODULE, "git", Some(p)).await.unwrap().unwrap();
    assert_eq!(u.ouvert, 100);
    assert_eq!(u.retenu, 0);
    assert_eq!(u.abandonne, 0);
}

/// Les trois compteurs, et la portée globale qui est la somme des projets.
#[tokio::test]
async fn trois_compteurs_deux_portees() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;

    usage::noter(&db, usage::PAGE, "git/etat", Some(a), Issue::Ouvert).await.unwrap();
    usage::noter(&db, usage::PAGE, "git/etat", Some(a), Issue::Retenu).await.unwrap();
    usage::noter(&db, usage::PAGE, "git/etat", Some(b), Issue::Ouvert).await.unwrap();
    usage::noter(&db, usage::PAGE, "git/etat", Some(b), Issue::Abandonne).await.unwrap();

    let ua = usage::lire(&db, usage::PAGE, "git/etat", Some(a)).await.unwrap().unwrap();
    assert_eq!((ua.ouvert, ua.retenu, ua.abandonne), (1, 1, 0));

    let global = usage::lire(&db, usage::PAGE, "git/etat", None).await.unwrap().unwrap();
    assert_eq!(
        (global.ouvert, global.retenu, global.abandonne),
        (2, 1, 1),
        "la globale est la somme, tenue à jour et non recalculée"
    );
}

/// Un niveau inconnu est refusé : le vocabulaire est celui du squelette.
#[tokio::test]
async fn un_niveau_inconnu_est_refuse() {
    let db = base().await;
    let message = usage::noter(&db, "fenetre", "x", None, Issue::Ouvert)
        .await
        .unwrap_err()
        .to_string();
    assert!(message.contains("niveau d'usage inconnu"), "{message}");
}

/* ── intra-vue-mesure ────────────────────────────────────────────────────── */

/// **Le coût constaté corrige le classement, jamais la déclaration.**
///
/// Deux vues à coût d'attention égal. L'une est toujours abandonnée : elle
/// coûte un cran de plus, et passe derrière. La ligne en base, elle, n'a pas
/// bougé.
#[tokio::test]
async fn une_vue_toujours_abandonnee_passe_derriere() {
    let db = base().await;
    let p = projet(&db).await;
    let lourde = v(&db, "tableau", "a-lourde", 1, 1).await;
    v(&db, "valeur", "b-legere", 1, 1).await;

    // Sans usage, l'ordre est celui de la richesse (tableau > valeur).
    let avant: Vec<String> = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .into_iter()
        .map(|j| j.vue.cible)
        .collect();
    assert_eq!(avant[0], "a-lourde");

    // Dix ouvertures, aucune retenue.
    for _ in 0..OBSERVATIONS_MIN * 2 {
        usage::noter(&db, usage::VUE, &lourde, Some(p), Issue::Ouvert).await.unwrap();
        usage::noter(&db, usage::VUE, &lourde, Some(p), Issue::Abandonne).await.unwrap();
    }

    let apres = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[]).await.unwrap();
    assert_eq!(apres[0].vue.cible, "b-legere", "la vue lue pour rien passe derrière");
    assert_eq!(
        apres[1].vue.cout_attention, 2,
        "un cran de plus en mémoire — c'est ce qui a reclassé"
    );

    // **La déclaration n'a pas bougé.**
    let en_base: i64 = sqlx::query_scalar("SELECT cout_attention FROM vue WHERE uid = ?")
        .bind(&lourde)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(en_base, 1, "la supposition d'origine reste lisible, donc discutable");
}

/// Sous le seuil d'observations, **rien ne change** : un coup de chance ne
/// renverse pas un classement.
#[tokio::test]
async fn sous_le_seuil_rien_ne_change() {
    let db = base().await;
    let p = projet(&db).await;
    let lourde = v(&db, "tableau", "a-lourde", 1, 1).await;
    v(&db, "valeur", "b-legere", 1, 1).await;

    for _ in 0..(OBSERVATIONS_MIN - 1) {
        usage::noter(&db, usage::VUE, &lourde, Some(p), Issue::Ouvert).await.unwrap();
        usage::noter(&db, usage::VUE, &lourde, Some(p), Issue::Abandonne).await.unwrap();
    }
    let jugees = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[]).await.unwrap();
    assert_eq!(jugees[0].vue.cible, "a-lourde", "pas assez d'observations pour conclure");
}

/// Une vue retenue presque toujours vaut **un cran de moins**.
#[tokio::test]
async fn une_vue_toujours_retenue_gagne_un_cran() {
    let db = base().await;
    let p = projet(&db).await;
    let riche = v(&db, "visualisation", "riche", 1, 2).await;
    v(&db, "valeur", "pauvre", 1, 1).await;

    // Au coup d'œil, la moins chère en attention gagne : `pauvre`.
    let avant = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[]).await.unwrap();
    assert_eq!(avant[0].vue.cible, "pauvre");

    for _ in 0..OBSERVATIONS_MIN * 2 {
        usage::noter(&db, usage::VUE, &riche, Some(p), Issue::Ouvert).await.unwrap();
        usage::noter(&db, usage::VUE, &riche, Some(p), Issue::Retenu).await.unwrap();
    }
    let apres = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[]).await.unwrap();
    // 2 → 1 : à égalité avec `pauvre`, et la richesse départage.
    assert_eq!(apres[0].vue.cible, "riche", "retenue à chaque fois, elle vaut ce qu'elle demande");
}

/// La fonction de correction est **pure** et ses bornes sont déclarées.
#[test]
fn la_correction_est_une_table_de_valeurs() {
    use usage::attention_constatee as f;
    assert_eq!(f(1, 0, 0), 1, "sans ouverture, la déclaration tient");
    assert_eq!(f(1, 2, 10), 2, "20 % retenu → un cran de plus");
    assert_eq!(f(3, 0, 10), 3, "jamais au-delà de l'échelle");
    assert_eq!(f(1, 7, 10), 1, "70 % : la déclaration tient");
    assert_eq!(f(2, 10, 10), 1, "100 % retenu → un cran de moins");
    assert_eq!(f(0, 10, 10), 0, "jamais en dessous de zéro");
}

/// **Test structurel** — l'usage corrige l'attention, **jamais le rendu**.
///
/// Miroir exact de S38, dimension inversée : la mesure d'exécution ne touche
/// jamais à l'attention, l'usage ne touche jamais au rendu. Chacune corrige ce
/// qu'elle sait mesurer, et seulement ça.
#[test]
fn l_usage_ne_touche_jamais_au_cout_de_rendu() {
    let source = include_str!("../src/usage.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("cout_rendu ="),
        "l'usage ne mesure pas le rendu : il n'a pas le droit d'y toucher"
    );
    assert!(
        !code.contains("cout_rendu:"),
        "et la structure Correction n'a aucun champ pour lui"
    );
    assert!(code.contains("v.cout_attention = constatee"));
}

/// **Test structurel** — le seuil est celui de S38, pas un second.
#[test]
fn le_seuil_est_celui_de_la_mesure() {
    let source = include_str!("../src/usage.rs");
    assert!(source.contains("pub use crate::mesure::OBSERVATIONS_MIN;"));
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("const OBSERVATIONS_MIN"),
        "un second seuil divergerait du premier"
    );
}

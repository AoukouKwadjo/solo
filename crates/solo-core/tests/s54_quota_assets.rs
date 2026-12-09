//! Test de session **S54** — phase D, tâche `archi-quota-assets`.
//!
//! « Poser **deux quotas de natures distinctes** sur les fichiers confiés. Le
//! quota de **rangement** borne l'arborescence — nombre de dossiers et d'entrées
//! par dossier — et se compte **en entrées, jamais en fichiers**, sans quoi un
//! seul lot de maquettes l'épuiserait. Le quota de **poids** borne la taille, par
//! fichier et au total, car une arborescence parfaitement rangée peut peser des
//! gigaoctets.
//!
//! Chacun s'applique à **deux seuils** : au-delà du premier on prévient et ça
//! passe, au-delà du second on **refuse à l'écriture** — jamais une surprise
//! découverte plus tard. »
//!
//! Trois exigences, trois groupes : deux natures, en entrées, deux seuils. La
//! dernière tâche du chemin, et elle protège les cinquante-trois autres du seul
//! échec qu'aucune n'avait prévu — celui qui arrive parce qu'on a trop bien
//! utilisé l'outil.

use solo_core::asset::{self, NouvelAsset};
use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::quota::{self, Verdict};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const MO: i64 = 1024 * 1024;

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s54_db_{}_{n}_{}",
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
            nom: "Quotas".into(),
            chemin: format!("/tmp/s54-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn confier(
    db: &Db,
    projet_id: i64,
    nom: &str,
    dossier: Option<&str>,
    taille: i64,
) -> solo_core::error::AppResult<asset::Asset> {
    asset::confier(
        db,
        projet_id,
        &NouvelAsset {
            nom: nom.into(),
            type_mime: "image/png".into(),
            taille,
            empreinte: nom.into(),
            source: "fichier".into(),
            dossier: dossier.map(str::to_string),
        },
    )
    .await
}

// ── « En entrées, jamais en fichiers » ──────────────────────────────────────

/// **La précision qui fait tout le quota de rangement.** Un lot de quarante
/// maquettes rangé dans un dossier compte pour **une** entrée là où on le range.
/// Compter en fichiers ferait épuiser le quota par un seul envoi légitime.
#[tokio::test]
async fn un_lot_range_compte_pour_une_entree() {
    let db = base().await;
    let range = projet(&db).await;
    let vrac = projet(&db).await;

    for i in 0..40 {
        confier(&db, range, &format!("m{i}.png"), Some("lot-maquettes"), 1024)
            .await
            .unwrap();
        confier(&db, vrac, &format!("m{i}.png"), None, 1024).await.unwrap();
    }

    let range = quota::etat(&db, range).await.unwrap();
    let vrac = quota::etat(&db, vrac).await.unwrap();
    assert_eq!(range.dossiers, 1);
    assert_eq!(vrac.dossiers, 0);
    assert_eq!(range.entrees_racine, 1, "le lot compte pour **une** entrée");
    assert_eq!(vrac.entrees_racine, 40, "les mêmes en vrac en comptent quarante");
    assert_eq!(
        range.entrees_max, 40,
        "…et le dossier du lot en contient bien quarante : c'est lui que borne \
         « entrées par dossier »"
    );
    db.close().await;
}

// ── Deux seuils ─────────────────────────────────────────────────────────────

/// Au-delà du premier seuil : **on prévient, et ça passe**. Le fichier entre, et
/// une trace est consignée — prévenir dans un retour que personne ne relit, ce
/// serait ne pas prévenir.
#[tokio::test]
async fn au_dela_du_premier_seuil_on_previent_et_ca_passe() {
    let db = base().await;
    let p = projet(&db).await;

    let gros = confier(&db, p, "capture.png", None, 8 * MO).await.unwrap();
    assert_eq!(gros.taille, 8 * MO, "il est bien entré");

    let anomalies = solo_core::anomalie::lister(&db, p).await.unwrap();
    let alerte = anomalies
        .iter()
        .find(|a| a.genre == quota::QUOTA_APPROCHE)
        .expect("le franchissement doit laisser une trace");
    assert!(alerte.detail.contains("Mo"), "{}", alerte.detail);
    assert!(
        alerte.detail.contains("Il entre"),
        "la trace doit dire que ça passe : {}",
        alerte.detail
    );
    db.close().await;
}

/// Au-delà du second : **refusé à l'écriture**. Pas une surprise à découvrir
/// plus tard — la même discipline que le concept inconnu (S15) et le cycle de
/// composition (S25).
#[tokio::test]
async fn au_dela_du_second_seuil_on_refuse_a_l_ecriture() {
    let db = base().await;
    let p = projet(&db).await;

    let erreur = confier(&db, p, "video.png", None, 40 * MO)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("n'entre pas"), "{erreur}");
    assert!(
        erreur.contains("encore temps"),
        "le refus doit dire qu'il arrive au bon moment : {erreur}"
    );

    // Rien n'a été écrit : le refus est **à l'écriture**.
    assert!(asset::lister(&db, p).await.unwrap().is_empty());
    db.close().await;
}

/// Le poids **total** a ses deux seuils aussi : une arborescence parfaitement
/// rangée peut peser des gigaoctets.
#[tokio::test]
async fn le_poids_total_a_ses_deux_seuils_aussi() {
    let db = base().await;
    let p = projet(&db).await;

    // Douze fichiers de 20 Mo : 240 Mo, au-delà du seuil d'alerte (100 Mo) et
    // sous celui de refus (250 Mo).
    for i in 0..12 {
        confier(&db, p, &format!("gros{i}.png"), Some("lot"), 20 * MO)
            .await
            .unwrap();
    }
    let etat = quota::etat(&db, p).await.unwrap();
    assert_eq!(etat.poids_total, 240 * MO);

    // Le treizième franchit le second seuil : refusé, alors qu'il est seul à
    // faire une taille tout à fait ordinaire.
    let erreur = confier(&db, p, "gros12.png", Some("lot"), 20 * MO)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("on n'ajoute plus"), "{erreur}");
    assert!(
        erreur.contains("Élaguer"),
        "le refus doit dire comment en sortir : {erreur}"
    );
    db.close().await;
}

// ── Deux natures, et il en faut vraiment deux ───────────────────────────────

/// Un seul quota ne peut pas tenir les deux bouts : mille fichiers minuscules
/// n'approchent aucun poids, et un seul gros fichier n'encombre aucun rangement.
#[tokio::test]
async fn les_deux_quotas_sont_de_natures_distinctes() {
    let db = base().await;

    // Beaucoup d'entrées, un poids dérisoire.
    let nombreux = projet(&db).await;
    for i in 0..60 {
        confier(&db, nombreux, &format!("p{i}.png"), None, 100).await.unwrap();
    }
    let etat = quota::etat(&db, nombreux).await.unwrap();
    assert!(etat.entrees_racine > quota::ENTREES_PREVIENT, "le rangement souffre");
    assert!(etat.poids_total < quota::POIDS_TOTAL_PREVIENT, "le poids, non");

    // Un poids sensible, une seule entrée.
    let lourd = projet(&db).await;
    confier(&db, lourd, "capture.png", None, 8 * MO).await.unwrap();
    let etat = quota::etat(&db, lourd).await.unwrap();
    assert_eq!(etat.entrees_max, 1, "le rangement va très bien");
    db.close().await;
}

// ── Ce que le quota ne doit pas interdire ───────────────────────────────────

/// Remplacer un fichier ne compte pas deux fois : un quota qui additionnerait
/// les deux versions interdirait de corriger une maquette trop lourde **par une
/// plus légère**.
#[tokio::test]
async fn remplacer_un_fichier_ne_compte_pas_deux_fois() {
    let db = base().await;
    let p = projet(&db).await;
    confier(&db, p, "maquette.png", None, 20 * MO).await.unwrap();

    confier(&db, p, "maquette.png", None, 1 * MO).await.unwrap();
    let etat = quota::etat(&db, p).await.unwrap();
    assert_eq!(etat.poids_total, MO, "seul le nouvel état compte (S50)");
    assert_eq!(asset::lister(&db, p).await.unwrap().len(), 1);
    db.close().await;
}

/// Un projet ordinaire ne rencontre jamais ces quotas : ils bornent l'abus, pas
/// l'usage.
#[tokio::test]
async fn un_usage_ordinaire_ne_rencontre_aucun_quota() {
    let db = base().await;
    let p = projet(&db).await;
    for i in 0..8 {
        confier(&db, p, &format!("maquette{i}.png"), Some("maquettes"), 400 * 1024)
            .await
            .unwrap();
    }
    assert!(matches!(
        quota::verifier(&db, p, ".solo/assets/maquettes/encore.png", 400 * 1024)
            .await
            .unwrap(),
        Verdict::Passe
    ));
    assert!(solo_core::anomalie::lister(&db, p).await.unwrap().is_empty());
    db.close().await;
}

// ── Les seuils eux-mêmes ────────────────────────────────────────────────────

/// Consulter n'écrit rien : un quota qu'on ne peut pas voir ne se découvre qu'en
/// le dépassant.
#[tokio::test]
async fn l_etat_se_consulte_sans_rien_ecrire() {
    let db = base().await;
    let p = projet(&db).await;
    confier(&db, p, "a.png", None, 1024).await.unwrap();

    let avant = asset::lister(&db, p).await.unwrap();
    let etat = quota::etat(&db, p).await.unwrap();
    assert_eq!(etat.dossiers_refuse, quota::DOSSIERS_REFUSE);
    assert_eq!(etat.entrees_previent, quota::ENTREES_PREVIENT);
    assert_eq!(etat.poids_total_refuse, quota::POIDS_TOTAL_REFUSE);
    assert_eq!(asset::lister(&db, p).await.unwrap(), avant);
    assert!(solo_core::anomalie::lister(&db, p).await.unwrap().is_empty());
    db.close().await;
}

/// Les seuils sont des **constantes déclarées** (S34), jamais dérivées de ce qui
/// est déjà rangé : un quota calculé sur l'existant l'entérine.
#[test]
fn les_seuils_ne_se_calculent_pas() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/quota.rs"),
    )
    .unwrap();
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("///"))
        .collect::<Vec<_>>()
        .join("\n");
    for calcul in ["AVG(", "MAX(taille)", "DOSSIERS_REFUSE *", "POIDS_TOTAL_REFUSE +"] {
        assert!(
            !production.contains(calcul),
            "« {calcul} » ferait bouger un quota, donc n'en ferait plus un"
        );
    }
    for seuil in [
        "pub const DOSSIERS_PREVIENT",
        "pub const DOSSIERS_REFUSE",
        "pub const ENTREES_PREVIENT",
        "pub const ENTREES_REFUSE",
        "pub const POIDS_FICHIER_PREVIENT",
        "pub const POIDS_FICHIER_REFUSE",
        "pub const POIDS_TOTAL_PREVIENT",
        "pub const POIDS_TOTAL_REFUSE",
    ] {
        assert!(source.contains(seuil), "« {seuil} » doit être déclaré");
    }
}

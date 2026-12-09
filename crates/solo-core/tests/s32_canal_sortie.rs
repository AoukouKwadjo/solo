//! Test de session **S32** — phase D, tâche `archi-canal-sortie`.
//!
//! « Déclarer les canaux de sortie — écran, document produit, envoi vers un
//! service tiers — **comme les fournisseurs sont déclarés en entrée**. La
//! symétrie est exacte : un service externe est une entrée quand on l'interroge
//! et un canal quand on lui parle. Ajouter un canal ne doit toucher qu'une table
//! de correspondance ; **s'il faut modifier les états, la frontière est mal
//! posée**. »
//!
//! Cette dernière phrase est un critère, donc un test — et c'est le plus
//! important du fichier.

use solo_core::canal::{self, NouveauCanal};
use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, NouveauFournisseur};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s32_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Canaux".into(),
            chemin: format!("/tmp/s32-{n}"),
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

async fn canal_de(db: &Db, concept: &str, genre: &str, cible: Option<&str>, m: i64, a: i64) {
    canal::declarer(
        db,
        &NouveauCanal {
            concept: concept.into(),
            genre: genre.into(),
            cible: cible.map(str::to_string),
            cout_machine: m,
            cout_attention: a,
        },
    )
    .await
    .unwrap();
}

// ── Le critère de la frontière ──────────────────────────────────────────────

/// **Le test qui compte.** Ajouter les canaux n'a pas touché aux états : si
/// `restitution.rs` avait dû changer, la frontière serait mal posée.
#[tokio::test]
async fn ajouter_un_canal_ne_touche_pas_aux_etats() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let etats = std::fs::read_to_string(manifeste.join("src/restitution.rs")).unwrap();
    // On vise les **identifiants**, pas les mots : `sortie` est un nom de
    // variable courant (« ce que la fonction rend »), et l'interdire ne dirait
    // rien du couplage. `canal::` ou `Canal`, si.
    for identifiant in ["canal::", "Canal", "destinataires", "genre-canal"] {
        assert!(
            !etats.contains(identifiant),
            "les états manipulent « {identifiant} » : la frontière est mal posée"
        );
    }
}

// ── La symétrie avec l'entrée ───────────────────────────────────────────────

/// « Un service externe est une **entrée** quand on l'interroge et un **canal**
/// quand on lui parle. » Le même service, déclaré deux fois de la même façon,
/// dans les deux sens — sans qu'aucun troisième objet n'ait été inventé.
#[tokio::test]
async fn le_meme_service_est_entree_et_sortie_sans_conflit() {
    let db = base().await;
    declarer(&db, &["etat-suivi"]).await;

    // On l'interroge…
    fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "etat-suivi".into(),
            genre: "adaptateur".into(),
            cible: Some("https://suivi.exemple".into()),
            cout_machine: 2,
            cout_attention: 0,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();
    // …et on lui parle.
    canal_de(
        &db,
        "etat-suivi",
        "service",
        Some("https://suivi.exemple"),
        2,
        0,
    )
    .await;

    let double = canal::double_sens(&db, "https://suivi.exemple").await.unwrap();
    assert_eq!(double, vec!["etat-suivi"], "la symétrie doit être interrogeable");
    db.close().await;
}

#[tokio::test]
async fn un_canal_se_declare_comme_une_voie() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["rapport"]).await;
    canal_de(&db, "rapport", "ecran", None, 0, 0).await;
    canal_de(&db, "rapport", "document", Some("rapport.md"), 1, 0).await;

    let destinataires = canal::destinataires(&db, p, "rapport").await.unwrap();
    assert_eq!(destinataires.len(), 2);
    // Même ordre que pour les voies : l'attention d'abord, puis la machine.
    assert_eq!(destinataires[0].genre, "ecran");
    assert_eq!(destinataires[1].genre, "document");
    db.close().await;
}

/// Un canal qui interrompt coûte comme une question : l'attention se compte
/// dans les deux sens, et ne s'additionne jamais au coût machine.
#[tokio::test]
async fn un_canal_qui_interrompt_passe_apres() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["alerte"]).await;
    // Une notification interrompt (attention 2) mais ne coûte rien à la machine.
    canal_de(&db, "alerte", "ecran", Some("notification"), 0, 2).await;
    // Un document coûte de la machine et n'interrompt personne.
    canal_de(&db, "alerte", "document", Some("journal.md"), 2, 0).await;

    let d = canal::destinataires(&db, p, "alerte").await.unwrap();
    assert_eq!(d[0].genre, "document", "ne pas interrompre d'abord");
    db.close().await;
}

// ── Portée, comme pour les voies ────────────────────────────────────────────

#[tokio::test]
async fn un_canal_de_projet_masque_celui_du_socle() {
    let db = base().await;
    let a = projet(&db).await;
    let b = projet(&db).await;
    declarer(&db, &["rapport"]).await;
    canal_de(&db, "rapport", "document", Some("global.md"), 1, 0).await;

    canal::declarer_pour(
        &db,
        &NouveauCanal {
            concept: "rapport".into(),
            genre: "document".into(),
            cible: Some("propre-a-a.md".into()),
            cout_machine: 1,
            cout_attention: 0,
        },
        Some(a),
    )
    .await
    .unwrap();

    let chez_a = canal::destinataires(&db, a, "rapport").await.unwrap();
    assert_eq!(chez_a.len(), 1);
    assert_eq!(chez_a[0].cible.as_deref(), Some("propre-a-a.md"));
    // Le socle reste valable ailleurs.
    let chez_b = canal::destinataires(&db, b, "rapport").await.unwrap();
    assert_eq!(chez_b[0].cible.as_deref(), Some("global.md"));
    db.close().await;
}

// ── Les mêmes refus qu'à l'entrée ───────────────────────────────────────────

#[tokio::test]
async fn les_trois_refus_sont_ceux_d_un_fournisseur() {
    let db = base().await;
    declarer(&db, &["rapport"]).await;

    // 1. concept non déclaré
    assert!(canal::declarer(
        &db,
        &NouveauCanal {
            concept: "jamais-declare".into(),
            genre: "ecran".into(),
            cible: None,
            cout_machine: 0,
            cout_attention: 0,
        }
    )
    .await
    .is_err());

    // 2. genre inconnu — et les genres connus sont proposés
    let erreur = canal::declarer(
        &db,
        &NouveauCanal {
            concept: "rapport".into(),
            genre: "pigeon-voyageur".into(),
            cible: None,
            cout_machine: 0,
            cout_attention: 0,
        },
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(erreur.contains("pigeon-voyageur"), "{erreur}");
    assert!(erreur.contains("ecran"), "les genres connus doivent être proposés");

    // 3. coût hors échelle
    assert!(canal::declarer(
        &db,
        &NouveauCanal {
            concept: "rapport".into(),
            genre: "ecran".into(),
            cible: None,
            cout_machine: 9,
            cout_attention: 0,
        }
    )
    .await
    .is_err());

    assert!(canal::lister(&db).await.unwrap().is_empty());
    db.close().await;
}

/// Un genre ajouté **en base** est utilisable aussitôt — quatrième dividende du
/// registre de S8.
#[tokio::test]
async fn un_genre_de_canal_ajoute_en_base_est_utilisable() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["rapport"]).await;

    solo_core::registre::definir(
        &db,
        &solo_core::registre::NouvelleEntree {
            registre: canal::REGISTRE_GENRE.into(),
            code: "courriel".into(),
            libelle: Some("Courriel".into()),
            description: None,
            ordre: 40,
        },
    )
    .await
    .unwrap();

    canal_de(&db, "rapport", "courriel", Some("moi@exemple"), 1, 1).await;
    assert_eq!(
        canal::destinataires(&db, p, "rapport").await.unwrap()[0].genre,
        "courriel"
    );
    db.close().await;
}

#[tokio::test]
async fn redeclarer_corrige_le_cout_sans_dupliquer() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["rapport"]).await;
    canal_de(&db, "rapport", "document", Some("r.md"), 1, 0).await;
    canal_de(&db, "rapport", "document", Some("r.md"), 3, 0).await;

    let d = canal::destinataires(&db, p, "rapport").await.unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].cout_machine, 3);
    db.close().await;
}

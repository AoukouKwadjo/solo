//! Test de session **S41** — phase D, tâche `archi-sync-extraction`.
//!
//! « Distinguer le durable du dérivé et du confidentiel. **Les secrets ne
//! sortent pas de leur machine, les binaires ne circulent pas, ce qui se
//! recalcule ne se transporte pas.** Réduire le périmètre avant de résoudre le
//! problème. »
//!
//! Trois interdits, trois tests — et un quatrième qui vaut plus que les trois
//! réunis : **toute table du schéma doit être classée**. C'est le seul mécanisme
//! qui empêche ce classement de vieillir, et donc la seule raison de lui faire
//! confiance dans six mois.

use solo_core::db::{self, Db};
use solo_core::extraction::{self, Nature};
use solo_core::magasin::{ElementCanonique, Magasin, MagasinSqlite};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s41_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un projet réel : `MagasinSqlite` refuse de porter un élément orphelin.
async fn projet(db: &Db) -> String {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Extraction".into(),
            chemin: format!("/tmp/s41p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .uid
}

fn element(uid: &str, type_code: &str, projet_uid: &str) -> ElementCanonique {
    ElementCanonique {
        uid: uid.into(),
        projet_uid: projet_uid.into(),
        type_code: type_code.into(),
        cle: Some(uid.into()),
        valeur: "\"x\"".into(),
        source: "test".into(),
    }
}

// ── La garde qui empêche le classement de vieillir ──────────────────────────

/// **Toute table du schéma est classée.** Ajouter une table sans décider si elle
/// voyage devient impossible sans faire rougir la suite — et une table oubliée
/// est exactement ce qui finit par transporter un secret.
#[tokio::test]
async fn toute_table_du_schema_est_classee() {
    let db = base().await;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' \
           AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations' ORDER BY name",
    )
    .fetch_all(&db)
    .await
    .unwrap();

    let mut oubliees = Vec::new();
    for t in &tables {
        if extraction::nature(t).is_none() {
            oubliees.push(t.clone());
        }
    }
    assert!(
        oubliees.is_empty(),
        "tables non classées : {oubliees:?}. Décide si elles voyagent, dans \
         `extraction::CLASSEMENT`."
    );

    // Et l'inverse : le classement ne parle d'aucune table qui n'existe pas —
    // sinon il rassurerait sur des choses disparues.
    for c in extraction::CLASSEMENT {
        assert!(
            tables.iter().any(|t| t == c.table),
            "« {} » est classée mais n'existe pas dans le schéma",
            c.table
        );
    }
    db.close().await;
}

// ── Les trois interdits ─────────────────────────────────────────────────────

/// « Les secrets ne sortent pas de leur machine. »
#[test]
fn les_secrets_ne_sortent_pas_de_leur_machine() {
    for secret in ["vault_secret", "credential"] {
        assert_eq!(extraction::nature(secret), Some(Nature::Confidentiel));
        assert!(!extraction::perimetre().contains(&secret));
    }
    // Et il n'existe aucun moyen de les faire voyager : le classement est un
    // `const`, et le module n'expose rien qui l'élargisse.
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/extraction.rs"),
    )
    .unwrap();
    assert!(source.contains("pub const CLASSEMENT: &[Classement]"));
    for elargir in ["pub fn ajouter", "pub fn classer", "pub fn autoriser", "static mut"] {
        assert!(
            !source.contains(elargir),
            "« {elargir} » ouvrirait le périmètre depuis l'extérieur"
        );
    }
}

/// « Les binaires ne circulent pas. » Leur route est ailleurs — `.solo/assets/`
/// poussé au dépôt git — et c'est écrit dans la raison du classement.
#[test]
fn les_binaires_ne_circulent_pas() {
    let media = extraction::classement("media").unwrap();
    assert_eq!(media.nature, Nature::Binaire);
    assert!(media.parce_que.contains("git"), "la route de remplacement doit être dite");
    assert!(!extraction::perimetre().contains(&"media"));
}

/// « Ce qui se recalcule ne se transporte pas. » Le transporter ferait discuter
/// deux machines de constats qu'aucune n'a décidés.
#[test]
fn ce_qui_se_recalcule_ne_se_transporte_pas() {
    for derive in ["anomalie", "observation", "mesure", "journal", "ingestion"] {
        assert_eq!(
            extraction::nature(derive),
            Some(Nature::Derive),
            "« {derive} » se recalcule ou ne décrit que sa machine"
        );
    }
    // Le journal en particulier : c'est le véhicule, pas la cargaison (S36).
    assert!(extraction::classement("journal").unwrap().parce_que.contains("magasin"));
}

/// Le cœur, lui, voyage — sinon le périmètre serait vide et la synchronisation
/// sans objet.
#[test]
fn ce_qui_a_ete_decide_voyage() {
    for durable in [
        "element_connaissance",
        "element_relation",
        "recette",
        "fournisseur",
        "memoire",
        "sollicitation",
        "registre_entree",
        "projet",
    ] {
        assert_eq!(extraction::nature(durable), Some(Nature::Durable), "{durable}");
    }
    assert!(
        extraction::perimetre().len() > 25,
        "réduire le périmètre n'est pas le vider"
    );
}

// ── L'asymétrie du registre ─────────────────────────────────────────────────

/// Le registre ouvert **ne sait qu'exclure**. C'est l'asymétrie qui rend
/// acceptable qu'une table de la base influence ce qui sort : dans ce sens-là,
/// une ligne insérée par erreur transporte moins, jamais plus.
#[tokio::test]
async fn un_registre_ne_peut_qu_exclure() {
    let db = base().await;
    let p = projet(&db).await;
    let magasin = MagasinSqlite::nouveau(&db);
    magasin
        .porter(&[
            element("uid-note", "note", &p),
            element("uid-cle", "cle-api", &p),
        ])
        .await
        .unwrap();

    // Sans registre, les deux sortent.
    let tout = extraction::extraire(&db, &magasin, None).await.unwrap();
    assert_eq!(tout.elements.len(), 2);
    assert!(tout.exclus.is_empty());

    // Une ligne de registre en retire un — et rien ne peut en ajouter.
    registre::definir(
        &db,
        &NouvelleEntree {
            registre: extraction::REGISTRE_TYPE_CONFIDENTIEL.into(),
            code: "cle-api".into(),
            libelle: Some("Clé d'API".into()),
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();

    let reduit = extraction::extraire(&db, &magasin, None).await.unwrap();
    assert_eq!(reduit.elements.len(), 1);
    assert_eq!(reduit.elements[0].uid, "uid-note");
    assert_eq!(reduit.exclus.len(), 1);
    assert_eq!(reduit.exclus[0].type_code, "cle-api");

    // Le registre ne peut pas faire voyager une table confidentielle : elle
    // n'est pas dans le périmètre, et le périmètre ne se lit pas en base.
    assert!(!extraction::perimetre().contains(&"vault_secret"));
    db.close().await;
}

// ── Ce que l'extraction rend ────────────────────────────────────────────────

/// Une extraction **dit ce qu'elle a laissé**. Silencieuse, elle laisserait
/// croire que tout est parti — et une donnée qu'on croit synchronisée est pire
/// qu'une donnée qu'on sait absente.
#[tokio::test]
async fn l_extraction_dit_ce_qu_elle_a_laisse() {
    let db = base().await;
    registre::definir(
        &db,
        &NouvelleEntree {
            registre: extraction::REGISTRE_TYPE_CONFIDENTIEL.into(),
            code: "mot-de-passe".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();

    let p = projet(&db).await;
    let magasin = MagasinSqlite::nouveau(&db);
    magasin
        .porter(&[element("uid-secret", "mot-de-passe", &p)])
        .await
        .unwrap();

    let e = extraction::extraire(&db, &magasin, None).await.unwrap();
    assert!(e.elements.is_empty());
    assert_eq!(e.exclus.len(), 1);
    assert!(e.exclus[0].parce_que.contains("ne sort pas de cette machine"));
    db.close().await;
}

/// L'extraction reprend **là où elle s'est arrêtée** : elle rend le rang qu'elle
/// a couvert, et repartir de ce rang ne redonne rien.
#[tokio::test]
async fn extraire_reprend_ou_elle_s_est_arretee() {
    let db = base().await;
    let p = projet(&db).await;
    let magasin = MagasinSqlite::nouveau(&db);
    magasin.porter(&[element("uid-a", "note", &p)]).await.unwrap();

    let premier = extraction::extraire(&db, &magasin, None).await.unwrap();
    assert_eq!(premier.elements.len(), 1);
    let rang = premier.rang.expect("un rang doit être rendu");

    let rien = extraction::extraire(&db, &magasin, Some(rang)).await.unwrap();
    assert!(rien.elements.is_empty(), "rien de neuf depuis ce rang");

    magasin.porter(&[element("uid-b", "note", &p)]).await.unwrap();
    let suite = extraction::extraire(&db, &magasin, Some(rang)).await.unwrap();
    assert_eq!(suite.elements.len(), 1);
    assert_eq!(suite.elements[0].uid, "uid-b");
    db.close().await;
}

/// En cas de doute, on ne transporte pas : une table absente du classement est
/// refusée, avec un message qui dit quoi faire.
#[test]
fn en_cas_de_doute_on_ne_transporte_pas() {
    let erreur = extraction::exiger("table_de_demain").unwrap_err().to_string();
    assert!(erreur.contains("non classée"), "{erreur}");
    assert!(erreur.contains("confidentiel"), "le message doit rappeler les natures");
}

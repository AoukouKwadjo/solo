//! Test de session **S49** — phase D, tâche `archi-ingestion-incrementale`.
//!
//! « **Ne relire que ce qui a changé**, au lieu de relire l'arbre entier et de
//! remplacer les sous-arbres. Le journal sait déjà, par construction, ce qui a
//! bougé depuis la dernière fois — c'est son **quatrième usage**, après
//! réconcilier, notifier et déclencher. La fréquence d'ingestion va monter
//! fortement avec les sources multiples et les réactions déclenchées ; sans
//! incrémental, ce coût croît sans raison. »
//!
//! Le coût dont parle l'idéation est devenu concret depuis S46 : chaque écriture
//! réveille l'orchestrateur, qui réévalue les déclencheurs. Une ré-ingestion qui
//! réécrit tout produit donc un réveil par élément — **pour rien**. Le test qui
//! porte la session mesure exactement ça.

use solo_core::db::{self, Db};
use solo_core::journal;
use solo_core::magasin::{ElementCanonique, Magasin, MagasinMemoire, MagasinSqlite};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service::{self as projets, admettre, Entrant, Lot};
use solo_core::provenance::Provenance;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s49_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> (i64, String) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let p = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Incrémental".into(),
            chemin: format!("/tmp/s49-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap();
    (p.id, p.uid)
}

/// Un lot de trois racines désignées, dont une avec deux enfants anonymes.
fn lot(valeur_a: &str, enfants: usize) -> Lot {
    let mut l = Lot::nouveau(Provenance::saisie(), "json");
    l.elements = vec![
        Entrant::nouveau("note", serde_json::json!(valeur_a)).avec_cle(Some("a".into())),
        Entrant::nouveau("note", serde_json::json!("b")).avec_cle(Some("b".into())),
        Entrant::nouveau("bloc", serde_json::json!("c"))
            .avec_cle(Some("c".into()))
            .avec_enfants(
                (0..enfants)
                    .map(|i| Entrant::nouveau("ligne", serde_json::json!(format!("l{i}"))))
                    .collect(),
            ),
    ];
    l
}

async fn taille_journal(db: &Db) -> usize {
    let m = MagasinSqlite::nouveau(db);
    m.journal(None).await.unwrap().len()
}

// ── Ne relire que ce qui a changé ───────────────────────────────────────────

/// **Une entrée qui ne change rien n'écrit rien.** Ni `UPDATE`, ni `maj_le`, ni
/// entrée de journal.
#[tokio::test]
async fn reingerer_le_meme_contenu_n_ecrit_rien() {
    let db = base().await;
    let (p, _) = projet(&db).await;

    let premier = admettre(&db, p, &lot("a", 2)).await.unwrap();
    assert_eq!(premier.elements, 5, "3 racines + 2 enfants");
    assert_eq!(premier.changes, 5, "tout est neuf");
    assert_eq!(premier.inchanges, 0);
    let apres_premier = taille_journal(&db).await;
    assert_eq!(apres_premier, 5);

    let second = admettre(&db, p, &lot("a", 2)).await.unwrap();
    assert_eq!(second.changes, 0, "rien n'a bougé");
    assert_eq!(second.inchanges, 5, "les cinq sont retrouvés identiques");
    assert_eq!(
        taille_journal(&db).await,
        apres_premier,
        "le journal ne doit pas bouger : personne n'a rien à apprendre"
    );
    db.close().await;
}

/// Une seule valeur modifiée : **une** écriture, **une** entrée de journal. Le
/// reste de l'arbre n'est pas touché.
#[tokio::test]
async fn un_seul_element_modifie_ne_fait_qu_une_ecriture() {
    let db = base().await;
    let (p, _) = projet(&db).await;
    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let avant = taille_journal(&db).await;

    let modifie = admettre(&db, p, &lot("a corrigé", 2)).await.unwrap();
    assert_eq!(modifie.changes, 1);
    assert_eq!(modifie.inchanges, 4);
    assert_eq!(taille_journal(&db).await, avant + 1);
    db.close().await;
}

/// `maj_le` ne bouge pas sur une ré-ingestion identique : sans quoi toute vue
/// « ce qui a changé récemment » deviendrait « tout, tout le temps ».
#[tokio::test]
async fn une_reingestion_identique_ne_touche_pas_maj_le() {
    let db = base().await;
    let (p, _) = projet(&db).await;
    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let avant: Vec<(String, String)> =
        sqlx::query_as("SELECT uid, maj_le FROM element_connaissance ORDER BY id")
            .fetch_all(&db)
            .await
            .unwrap();

    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let apres: Vec<(String, String)> =
        sqlx::query_as("SELECT uid, maj_le FROM element_connaissance ORDER BY id")
            .fetch_all(&db)
            .await
            .unwrap();
    assert_eq!(avant, apres, "ni identité ni date de mise à jour ne bougent");
    db.close().await;
}

// ── Ce que ça évite, concrètement ───────────────────────────────────────────

/// **Le test qui porte la session.** Depuis S46, chaque écriture réveille
/// l'orchestrateur. Une ré-ingestion identique ne doit donc réveiller
/// **personne** — sinon le coût de l'ingestion croît avec le nombre de
/// déclencheurs, sans qu'aucun ne serve à rien.
#[tokio::test]
async fn reingerer_a_l_identique_ne_reveille_personne() {
    let db = base().await;
    let (p, _) = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);

    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let premier = solo_core::orchestrateur::reagir(&db, &m, p).await.unwrap();
    assert_eq!(premier.lus, 5, "l'ingestion réveille bien l'orchestrateur");

    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let second = solo_core::orchestrateur::reagir(&db, &m, p).await.unwrap();
    assert_eq!(second.lus, 0, "une ré-ingestion identique ne réveille personne");
    db.close().await;
}

/// Le journal ne décrit **que** ce qui a changé — c'est ce qui en fait un canal
/// d'observation utilisable (S45) plutôt qu'un flux de bruit.
#[tokio::test]
async fn le_journal_ne_decrit_que_les_vrais_changements() {
    let db = base().await;
    let (p, _) = projet(&db).await;
    let m = MagasinSqlite::nouveau(&db);
    journal::s_abonner(&db, &m, "lecteur", journal::Depart::Origine)
        .await
        .unwrap();

    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let vu = journal::nouveautes(&db, &m, "lecteur").await.unwrap();
    journal::accuser(&db, "lecteur", vu.a_accuser.unwrap()).await.unwrap();

    for _ in 0..5 {
        admettre(&db, p, &lot("a", 2)).await.unwrap();
    }
    assert!(
        journal::nouveautes(&db, &m, "lecteur").await.unwrap().evenements.is_empty(),
        "cinq ré-ingestions identiques, rien à annoncer"
    );
    db.close().await;
}

// ── Les sous-arbres ne sont plus remplacés ──────────────────────────────────

/// « …au lieu de **remplacer les sous-arbres** ». Un enfant anonyme garde son
/// identité d'une entrée à l'autre : il est retrouvé à sa place, pas détruit
/// puis recréé. La garantie de S5, que S14 avait étendue aux enfants désignés,
/// vaut désormais pour tous.
#[tokio::test]
async fn un_enfant_anonyme_garde_son_identite() {
    let db = base().await;
    let (p, _) = projet(&db).await;
    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let avant: Vec<String> = sqlx::query_scalar(
        "SELECT uid FROM element_connaissance WHERE cle IS NULL ORDER BY ordre",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(avant.len(), 2);

    admettre(&db, p, &lot("a", 2)).await.unwrap();
    let apres: Vec<String> = sqlx::query_scalar(
        "SELECT uid FROM element_connaissance WHERE cle IS NULL ORDER BY ordre",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(avant, apres, "un enfant anonyme n'est plus détruit puis recréé");
    db.close().await;
}

/// Ce que la source n'apporte plus disparaît quand même : l'incrémental ne doit
/// pas se transformer en accumulation.
#[tokio::test]
async fn un_enfant_retire_de_la_source_disparait() {
    let db = base().await;
    let (p, _) = projet(&db).await;
    admettre(&db, p, &lot("a", 3)).await.unwrap();
    assert_eq!(compte_anonymes(&db).await, 3);

    let reduit = admettre(&db, p, &lot("a", 1)).await.unwrap();
    assert_eq!(reduit.retires, 2, "les deux en trop sont retirés");
    assert_eq!(compte_anonymes(&db).await, 1);
    db.close().await;
}

async fn compte_anonymes(db: &Db) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM element_connaissance WHERE cle IS NULL")
        .fetch_one(db)
        .await
        .unwrap()
}

// ── Le contrat de magasin aussi ─────────────────────────────────────────────

/// La même règle vaut pour le troisième verbe du contrat (S36), et sur **les
/// deux** implémentations : porter à l'identique n'est pas une transition.
#[tokio::test]
async fn porter_a_l_identique_n_est_pas_une_transition() {
    let db = base().await;
    let (_, projet_uid) = projet(&db).await;

    async fn eprouver(m: &dyn Magasin, projet_uid: &str) {
        let e = ElementCanonique {
            uid: "uid-a".into(),
            projet_uid: projet_uid.into(),
            type_code: "note".into(),
            cle: Some("a".into()),
            valeur: "\"un\"".into(),
            source: "test".into(),
        };
        assert_eq!(m.porter(std::slice::from_ref(&e)).await.unwrap(), 1);
        assert_eq!(m.journal(None).await.unwrap().len(), 1);

        // Trois fois le même : toujours une seule transition.
        for _ in 0..3 {
            assert_eq!(m.porter(std::slice::from_ref(&e)).await.unwrap(), 1);
        }
        assert_eq!(m.journal(None).await.unwrap().len(), 1, "rien n'a changé");

        // Une vraie modification, elle, se voit.
        let corrige = ElementCanonique {
            valeur: "\"deux\"".into(),
            ..e
        };
        m.porter(&[corrige]).await.unwrap();
        assert_eq!(m.journal(None).await.unwrap().len(), 2);
    }

    eprouver(&MagasinSqlite::nouveau(&db), &projet_uid).await;
    eprouver(&MagasinMemoire::nouveau(), &projet_uid).await;
    db.close().await;
}

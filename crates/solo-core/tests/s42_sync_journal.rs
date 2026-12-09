//! Test de session **S42** — phase D, tâche `archi-sync-journal`.
//!
//! « **Consigner les changements au lieu de comparer des états.** Un journal se
//! rejoue, se reprend là où il s'est interrompu, et **raconte ce qui s'est
//! passé** — ce qu'aucune comparaison d'états ne saura jamais dire. »
//!
//! Trois propriétés, trois tests. Le dernier est le plus intéressant : il
//! construit **deux magasins au même état final** et montre que la comparaison
//! des deux ne dit rien, là où les journaux disent tout.

use solo_core::db::{self, Db};
use solo_core::journal;
use solo_core::magasin::{ElementCanonique, FiltreElements, Magasin, MagasinMemoire, MagasinSqlite};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s42_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> String {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Journal".into(),
            chemin: format!("/tmp/s42p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .uid
}

fn element(uid: &str, projet_uid: &str, valeur: &str) -> ElementCanonique {
    ElementCanonique {
        uid: uid.into(),
        projet_uid: projet_uid.into(),
        type_code: "note".into(),
        cle: Some(uid.into()),
        valeur: valeur.into(),
        source: "test".into(),
    }
}

async fn contenu(m: &dyn Magasin) -> Vec<ElementCanonique> {
    let mut v = m.retrouver(&FiltreElements::default()).await.unwrap();
    v.sort_by(|a, b| a.uid.cmp(&b.uid));
    v
}

// ── 1. Se rejoue ────────────────────────────────────────────────────────────

/// **Un magasin vide devient l'égal de l'autre sans qu'on ait comparé leurs
/// contenus.** C'est toute la thèse de la tâche : on suit le fil des
/// changements, on ne diffe rien.
#[tokio::test]
async fn le_journal_se_rejoue_sur_un_magasin_vide() {
    let db = base().await;
    let p = projet(&db).await;
    let source = MagasinSqlite::nouveau(&db);
    source
        .porter(&[
            element("uid-a", &p, "\"un\""),
            element("uid-b", &p, "\"deux\""),
            element("uid-c", &p, "\"trois\""),
        ])
        .await
        .unwrap();

    // Le magasin le plus pauvre qu'on ait à satisfaire (S36) fait la cible.
    let cible = MagasinMemoire::nouveau();
    let rejeu = journal::rejouer(&source, &cible, None, None).await.unwrap();

    assert_eq!(rejeu.appliquees, 3);
    assert!(rejeu.ignorees.is_empty());
    assert_eq!(contenu(&source).await, contenu(&cible).await);
    db.close().await;
}

/// Rejouer deux fois ne double rien : porter un `uid` déjà présent le remplace
/// (S36). Sans cette propriété, une reprise après incertitude serait impossible
/// — il faudrait savoir *exactement* où on s'était arrêté, ce que personne ne
/// sait après une coupure.
#[tokio::test]
async fn rejouer_deux_fois_ne_double_rien() {
    let db = base().await;
    let p = projet(&db).await;
    let source = MagasinSqlite::nouveau(&db);
    source.porter(&[element("uid-a", &p, "\"un\"")]).await.unwrap();

    let cible = MagasinMemoire::nouveau();
    journal::rejouer(&source, &cible, None, None).await.unwrap();
    journal::rejouer(&source, &cible, None, None).await.unwrap();

    assert_eq!(contenu(&cible).await.len(), 1);
    db.close().await;
}

// ── 2. Se reprend là où il s'est interrompu ─────────────────────────────────

/// Une reprise interrompue repart du **dernier rang atteint**, pas du début. Le
/// rang est la seule chose à retenir entre deux tentatives — ni date, ni
/// inventaire.
#[tokio::test]
async fn le_journal_se_reprend_ou_il_s_est_interrompu() {
    let db = base().await;
    let p = projet(&db).await;
    let source = MagasinSqlite::nouveau(&db);
    for i in 0..10 {
        source
            .porter(&[element(&format!("uid-{i}"), &p, "\"x\"")])
            .await
            .unwrap();
    }

    let cible = MagasinMemoire::nouveau();
    // La coupure : trois transitions, puis plus rien.
    let partiel = journal::rejouer(&source, &cible, None, Some(3)).await.unwrap();
    assert_eq!(partiel.appliquees, 3);
    assert_eq!(contenu(&cible).await.len(), 3);
    let rang = partiel.rang_atteint.expect("un rang doit être rendu");

    // La reprise, avec pour seule mémoire ce rang.
    let suite = journal::rejouer(&source, &cible, Some(rang), None).await.unwrap();
    assert_eq!(suite.appliquees, 7, "ni les trois premières, ni le début");
    assert_eq!(contenu(&source).await, contenu(&cible).await);

    // Et une reprise de plus ne trouve rien : le fil est épuisé.
    let fin = journal::rejouer(&source, &cible, suite.rang_atteint, None)
        .await
        .unwrap();
    assert_eq!(fin.appliquees, 0);
    assert_eq!(fin.rang_atteint, None, "rien de traité, donc aucun rang atteint");
    db.close().await;
}

// ── 3. Raconte ce qu'une comparaison d'états ne dirait pas ──────────────────

/// **Le test qui justifie la tâche.** Deux magasins **au même état final**, dont
/// l'un a été corrigé deux fois. Comparer les contenus ne montre rien ; les
/// journaux, eux, racontent deux histoires différentes.
#[tokio::test]
async fn deux_etats_identiques_ne_racontent_pas_la_meme_histoire() {
    let db = base().await;
    let p = projet(&db).await;

    // A : une valeur écrite, puis corrigée, puis recorrigée.
    let a = MagasinSqlite::nouveau(&db);
    a.porter(&[element("uid-x", &p, "\"brouillon\"")]).await.unwrap();
    a.porter(&[element("uid-x", &p, "\"presque\"")]).await.unwrap();
    a.porter(&[element("uid-x", &p, "\"final\"")]).await.unwrap();

    // B : la même valeur, écrite une fois.
    let b = MagasinMemoire::nouveau();
    b.porter(&[element("uid-x", &p, "\"final\"")]).await.unwrap();

    // Les états sont indiscernables.
    assert_eq!(contenu(&a).await, contenu(&b).await);

    // Les journaux, non.
    let recit_a = journal::recit(&a, None).await.unwrap();
    let recit_b = journal::recit(&b, None).await.unwrap();
    assert_eq!(recit_a.len(), 3, "trois passages sur la même valeur");
    assert_eq!(recit_b.len(), 1, "un seul");
    assert!(
        recit_a[0].phrase.contains("élément porté") && recit_a[0].phrase.contains("uid-x"),
        "{}",
        recit_a[0].phrase
    );

    // Les rangs croissent : le récit a un ordre, ce qu'aucun état n'a.
    for paire in recit_a.windows(2) {
        assert!(paire[1].rang > paire[0].rang);
    }
    db.close().await;
}

/// Ce que la mémoire écrit laisse une trace elle aussi : la couche décision
/// n'est pas hors du journal, sans quoi la moitié de ce qui voyage changerait
/// sans que rien ne le dise.
#[tokio::test]
async fn ecrire_en_memoire_laisse_une_trace() {
    let db = base().await;
    let projet_id = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Mémoire".into(),
            chemin: format!("/tmp/s42m-{}", solo_core::identite::nouvel_uid()),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    solo_core::concept::declarer(
        &db,
        &solo_core::concept::NouveauConcept {
            code: "port-dev".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    solo_core::memoire::noter(&db, projet_id, "port-dev", "8080", "saisie")
        .await
        .unwrap();

    let magasin = MagasinSqlite::nouveau(&db);
    let recit = journal::recit(&magasin, None).await.unwrap();
    let trace = recit
        .iter()
        .find(|e| e.quoi == journal::MEMOIRE_NOTEE)
        .expect("écrire en mémoire doit se consigner");
    assert_eq!(trace.sujet, "port-dev");
    assert!(trace.phrase.contains("saisie"), "{}", trace.phrase);
    // La **valeur** n'entre pas dans le journal : elle vit dans la table.
    assert!(!trace.phrase.contains("8080"), "{}", trace.phrase);
    db.close().await;
}

// ── Les bornes du rejeu, dites plutôt que tues ──────────────────────────────

/// Le contrat de magasin ne transporte que des éléments (S36). Une transition
/// qui concerne autre chose est **rendue dans `ignorees`** avec sa raison —
/// jamais passée sous silence, ce qui laisserait croire à une réplique complète.
#[tokio::test]
async fn le_rejeu_dit_ce_qu_il_ne_sait_pas_transporter() {
    let db = base().await;
    let projet_id = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Bornes".into(),
            chemin: format!("/tmp/s42b-{}", solo_core::identite::nouvel_uid()),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    solo_core::concept::declarer(
        &db,
        &solo_core::concept::NouveauConcept {
            code: "port-dev".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    solo_core::memoire::noter(&db, projet_id, "port-dev", "8080", "saisie")
        .await
        .unwrap();

    let source = MagasinSqlite::nouveau(&db);
    let cible = MagasinMemoire::nouveau();
    let rejeu = journal::rejouer(&source, &cible, None, None).await.unwrap();

    assert_eq!(rejeu.appliquees, 0);
    assert_eq!(rejeu.ignorees.len(), 1);
    assert_eq!(rejeu.ignorees[0].quoi, journal::MEMOIRE_NOTEE);
    assert!(rejeu.ignorees[0].parce_que.contains("éléments canoniques"));
    db.close().await;
}

/// Le vocabulaire du journal est **fermé** : ce qui se consigne finira dans un
/// canal, et un genre inventé à chaud ne voudrait rien dire sur une autre
/// machine.
#[tokio::test]
async fn on_ne_consigne_pas_un_genre_invente() {
    let db = base().await;
    let erreur = journal::consigner(&db, "element-evapore", "uid-x", "")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("genre de transition inconnu"), "{erreur}");
    assert!(erreur.contains("fermé"), "{erreur}");
    assert!(erreur.contains("element-porte"), "le refus doit lister ce qui existe");
    db.close().await;
}

/// **On ne consigne que ce qui voyage** : chaque genre nomme une table
/// **durable** au sens de S41. Journaliser une table dérivée remplirait le canal
/// de ce qui, par construction, n'y entre pas.
#[test]
fn chaque_genre_concerne_une_table_qui_voyage() {
    for g in journal::GENRES {
        assert_eq!(
            solo_core::extraction::nature(g.table),
            Some(solo_core::extraction::Nature::Durable),
            "« {} » consigne sur « {} », qui ne voyage pas",
            g.quoi,
            g.table
        );
    }
}

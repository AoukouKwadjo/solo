//! Test de session **S43** — phase D, tâche `archi-sync-compteur`.
//!
//! « Donner à chaque magasin **son propre compteur d'écritures** et comparer des
//! **ensembles plutôt que des dates**. Si l'un contient l'autre, la descendance
//! est établie **sans autorité centrale** ; sinon, la divergence est réelle et
//! mérite d'être signalée. »
//!
//! Le scénario complet tient en un test : deux magasins réels, l'un rejoue
//! l'autre (S42), les deux écrivent chacun de leur côté, et l'inclusion dit à
//! chaque étape ce qu'il en est — sans qu'aucun ne soit le serveur, et sans
//! qu'aucune date n'intervienne.

use solo_core::db::{self, Db};
use solo_core::horloge::{self, Horloge, Relation};
use solo_core::journal;
use solo_core::magasin::{ElementCanonique, Magasin, MagasinSqlite};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s43_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, chemin: &str) -> String {
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Horloge".into(),
            chemin: chemin.into(),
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

fn horloge_de(paires: &[(&str, i64)]) -> Horloge {
    let mut h = Horloge::nouvelle();
    for (m, r) in paires {
        h.noter(m, *r);
    }
    h
}

// ── Le scénario complet, sur deux magasins réels ────────────────────────────

/// **Le test de la session.** Deux magasins, chacun avec son compteur, et les
/// trois situations que l'inclusion doit distinguer.
#[tokio::test]
async fn deux_magasins_se_comparent_par_inclusion() {
    let db_a = base().await;
    let db_b = base().await;
    // **Le même projet des deux côtés.** `projet` est durable (S41) et voyagera
    // donc un jour ; le canal qui le transporte n'existe pas encore, alors le
    // test le pose lui-même — avec le **même `uid`**, puisque c'est lui qui
    // voyage et non l'identifiant local (S5).
    let p_a = projet(&db_a, "/tmp/s43-a").await;
    let p_b = p_a.clone();
    sqlx::query(
        "INSERT INTO projet (nom, chemin, source_detection, uid) VALUES (?, ?, 'manuel', ?)",
    )
    .bind("Horloge")
    .bind("/tmp/s43-b")
    .bind(&p_b)
    .execute(&db_b)
    .await
    .unwrap();
    let a = MagasinSqlite::nouveau(&db_a);
    let b = MagasinSqlite::nouveau(&db_b);

    // Chaque magasin reçoit son identité à sa première ouverture, et la garde.
    let uid_a = horloge::identite(&db_a).await.unwrap();
    let uid_b = horloge::identite(&db_b).await.unwrap();
    assert_ne!(uid_a, uid_b, "deux magasins ne partagent pas une identité");
    assert_eq!(
        horloge::identite(&db_a).await.unwrap(),
        uid_a,
        "une identité ne se réattribue pas"
    );

    // ── 1. A écrit, B ne sait rien : A descend de B ─────────────────────────
    a.porter(&[
        element("uid-1", &p_a, "\"un\""),
        element("uid-2", &p_a, "\"deux\""),
    ])
    .await
    .unwrap();

    let h_a = horloge::horloge(&db_a, &a).await.unwrap();
    let h_b = horloge::horloge(&db_b, &b).await.unwrap();
    assert_eq!(h_a.rang(&uid_a), 2);
    assert_eq!(h_b.rang(&uid_a), 0, "B n'a jamais entendu parler de A");

    let v = horloge::comparer(&h_a, &h_b);
    assert_eq!(v.relation, Relation::Descend);
    assert!(v.parce_que.contains("descendance est établie"), "{}", v.parce_que);

    // ── 2. B rejoue A (S42) et note jusqu'où il a lu : plus de divergence ───
    let rejeu = journal::rejouer(&a, &b, None, None).await.unwrap();
    horloge::noter(&db_b, &uid_a, rejeu.rang_atteint.unwrap())
        .await
        .unwrap();

    let h_b = horloge::horloge(&db_b, &b).await.unwrap();
    assert_eq!(h_b.rang(&uid_a), 2, "B sait maintenant ce que A avait écrit");
    assert!(
        h_b.contient(&h_a),
        "B connaît tout ce que A connaît : la descendance est établie"
    );
    assert_eq!(
        horloge::comparer(&h_a, &h_b).relation,
        Relation::Ascend,
        "vu de A, c'est B qui en sait plus — il a aussi ses propres écritures"
    );

    // ── 3. Les deux écrivent sans se voir : divergence réelle ───────────────
    a.porter(&[element("uid-3", &p_a, "\"trois\"")]).await.unwrap();
    b.porter(&[element("uid-4", &p_b, "\"quatre\"")]).await.unwrap();

    let h_a = horloge::horloge(&db_a, &a).await.unwrap();
    let h_b = horloge::horloge(&db_b, &b).await.unwrap();
    let v = horloge::comparer(&h_a, &h_b);
    assert_eq!(v.relation, Relation::Divergentes);
    assert!(!v.manque_ici.is_empty() && !v.manque_la_bas.is_empty());
    assert!(
        v.parce_que.contains("sans voir l'autre"),
        "{}",
        v.parce_que
    );

    db_a.close().await;
    db_b.close().await;
}

/// L'horloge se rafraîchit **par tranches** : on ne relit que ce qui a été
/// consigné depuis le dernier rang connu. Relire tout le journal à chaque
/// comparaison serait la « comparaison d'états » que S42 remplace.
#[tokio::test]
async fn l_horloge_se_rafraichit_sans_relire_tout_le_journal() {
    let db = base().await;
    let p = projet(&db, "/tmp/s43-inc").await;
    let m = MagasinSqlite::nouveau(&db);
    let moi = horloge::identite(&db).await.unwrap();

    for i in 0..5 {
        m.porter(&[element(&format!("uid-{i}"), &p, "\"x\"")])
            .await
            .unwrap();
    }
    assert_eq!(horloge::horloge(&db, &m).await.unwrap().rang(&moi), 5);

    m.porter(&[element("uid-5", &p, "\"x\"")]).await.unwrap();
    assert_eq!(horloge::horloge(&db, &m).await.unwrap().rang(&moi), 6);

    // Le rang est persisté : une nouvelle lecture repart de là, pas de zéro.
    let (rang,): (i64,) = sqlx::query_as("SELECT rang FROM horloge WHERE local = 1")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(rang, 6);
    db.close().await;
}

// ── Les propriétés que l'idéation exige ─────────────────────────────────────

/// « Comparer des **ensembles** plutôt que des **dates**. » Deux machines n'ont
/// pas la même heure, et celle qui retarde perdrait toujours — sans que personne
/// s'en aperçoive, puisque le résultat aurait l'air normal.
#[test]
fn la_comparaison_ne_regarde_aucune_date() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/horloge.rs"),
    )
    .unwrap();
    let bloc = source
        .split("pub fn comparer")
        .nth(1)
        .expect("la comparaison doit exister")
        .split("\n}")
        .next()
        .unwrap();
    for date in ["quand", "strftime", "maj_le", "cree_le", "SystemTime", "Instant"] {
        assert!(
            !bloc.contains(date),
            "la comparaison regarde « {date} » : deux machines n'ont pas la même heure"
        );
    }
}

/// « **Sans autorité centrale.** » Aucun magasin n'est le serveur : la
/// comparaison est symétrique, et le module ne connaît pas le vocabulaire de la
/// hiérarchie.
#[test]
fn aucun_magasin_n_est_le_serveur() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/horloge.rs"),
    )
    .unwrap();
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for hierarchie in ["maitre", "esclave", "serveur_de_reference", "autorite"] {
        assert!(
            !production.contains(hierarchie),
            "« {hierarchie} » introduirait une autorité que l'idéation exclut"
        );
    }

    // Et l'inversion des arguments inverse exactement la réponse.
    let vieux = horloge_de(&[("A", 2)]);
    let neuf = horloge_de(&[("A", 4)]);
    assert_eq!(horloge::comparer(&neuf, &vieux).relation, Relation::Descend);
    assert_eq!(horloge::comparer(&vieux, &neuf).relation, Relation::Ascend);
}

/// La divergence est **signalée**, pas tranchée. `archi-sync-conflit-question`
/// en fera une question posée ; ici, aucune fonction ne désigne un gagnant.
#[test]
fn la_divergence_ne_designe_aucun_gagnant() {
    let a = horloge_de(&[("A", 5), ("B", 1)]);
    let b = horloge_de(&[("A", 3), ("B", 4)]);
    let v = horloge::comparer(&a, &b);
    assert_eq!(v.relation, Relation::Divergentes);
    assert!(
        v.parce_que.contains("pas en devinant qui a raison"),
        "{}",
        v.parce_que
    );

    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/horloge.rs"),
    )
    .unwrap();
    for resolution in ["fn resoudre", "fn gagnant", "fn fusionner", "fn trancher"] {
        assert!(
            !source.contains(resolution),
            "« {resolution} » serait une machinerie de résolution — ce que l'idéation \
             renonce explicitement à écrire"
        );
    }
}

/// L'identité du magasin **ne voyage pas** (S41) : la transporter donnerait deux
/// magasins de même nom, et l'inclusion deviendrait fausse dans les deux sens.
#[test]
fn l_identite_du_magasin_ne_voyage_pas() {
    assert_eq!(
        solo_core::extraction::nature("horloge"),
        Some(solo_core::extraction::Nature::Derive)
    );
    assert!(!solo_core::extraction::perimetre().contains(&"horloge"));
}

/// Le contrat de magasin ne gagne **pas** un quatrième verbe pour porter son
/// identité : c'est ce qui laisse la porte ouverte aux magasins pauvres (S36).
/// L'identité est portée à côté, par celui qui ouvre le magasin.
#[test]
fn le_contrat_de_magasin_n_a_pas_grossi() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/magasin.rs"),
    )
    .unwrap();
    let bloc = source
        .split("pub trait Magasin")
        .nth(1)
        .unwrap()
        .split("\n}")
        .next()
        .unwrap();
    assert_eq!(bloc.matches("fn ").count(), 3);
    assert!(!bloc.contains("identite"), "l'identité n'est pas demandée au magasin");
}

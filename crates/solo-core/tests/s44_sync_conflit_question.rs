//! Test de session **S44** — phase D, tâche `archi-sync-conflit-question`.
//!
//! « **Renoncer à écrire une machinerie de résolution** qui ne s'exécuterait
//! presque jamais, et donc ne serait jamais éprouvée. Présenter la divergence et
//! laisser l'utilisateur trancher — **il apprend au passage que deux appareils
//! ont divergé.** »
//!
//! Une tâche dont le contenu est un renoncement se teste par ce qui **n'existe
//! pas** autant que par ce qui existe : pas de fusion, pas de recommandation,
//! pas de question quand il n'y a rien à demander.

use solo_core::db::{self, Db};
use solo_core::divergence;
use solo_core::horloge::{self, Horloge, Relation};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::sollicitation;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s44_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let db = db::connect(&dossier.join("solo.db")).await.unwrap();
    // Le concept `magasin-retenu` vient du socle embarqué (S23) : le vocabulaire
    // dont l'outil a besoin pour lui-même se déclare comme le reste.
    solo_core::socle::amorcer(&db).await.unwrap();
    db
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Divergence".into(),
            chemin: format!("/tmp/s44p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

fn horloge_de(paires: &[(&str, i64)]) -> Horloge {
    let mut h = Horloge::nouvelle();
    for (m, r) in paires {
        h.noter(m, *r);
    }
    h
}

/// Deux horloges qui ont écrit chacune sans voir l'autre.
fn divergentes() -> (Horloge, Horloge) {
    (horloge_de(&[("A", 5), ("B", 1)]), horloge_de(&[("A", 3), ("B", 4)]))
}

// ── Ce qui existe ───────────────────────────────────────────────────────────

/// **Une divergence devient une question posée** — et une question ordinaire,
/// qui survit à la fermeture de l'app comme toutes les autres (S20).
#[tokio::test]
async fn une_divergence_devient_une_question() {
    let db = base().await;
    let p = projet(&db).await;
    let (a, b) = divergentes();
    let verdict = horloge::comparer(&a, &b);
    assert_eq!(verdict.relation, Relation::Divergentes);

    let posee = divergence::poser(&db, p, "A", "B", &verdict)
        .await
        .unwrap()
        .expect("une divergence doit produire une question");

    assert_eq!(posee.sollicitation.concept, divergence::CONCEPT);
    assert_eq!(posee.sollicitation.statut, sollicitation::OUVERTE);
    assert_eq!(posee.choix, vec!["A".to_string(), "B".to_string()]);

    // C'est une **question**, jamais une proposition : proposer une valeur
    // pré-remplie reviendrait à dire qu'on sait laquelle est la bonne.
    assert_eq!(posee.sollicitation.genre, "question");
    assert!(posee.sollicitation.proposee.is_none());
    db.close().await;
}

/// « Il apprend au passage que deux appareils ont divergé. » Le libellé nomme
/// les magasins, compte les écritures de chaque côté, et dit ce que choisir
/// entraîne.
#[tokio::test]
async fn la_question_explique_au_lieu_de_demander_a_ou_b() {
    let db = base().await;
    let p = projet(&db).await;
    let (a, b) = divergentes();
    let posee = divergence::poser(&db, p, "poste", "portable", &horloge::comparer(&a, &b))
        .await
        .unwrap()
        .unwrap();

    let texte = &posee.sollicitation.libelle;
    assert!(texte.contains("Deux appareils ont divergé"), "{texte}");
    assert!(texte.contains("poste") && texte.contains("portable"), "{texte}");
    assert!(texte.contains("écriture(s)"), "{texte}");
    assert!(texte.contains("Rien n'est perdu"), "{texte}");
    assert!(
        texte.contains("son journal sera rejoué"),
        "la conséquence du choix doit être dite : {texte}"
    );
    db.close().await;
}

/// Trancher **range** la décision et dit ce qu'elle entraîne — sans agir. Le
/// rejeu est le travail de `journal::rejouer`, qui demande les deux magasins.
#[tokio::test]
async fn trancher_range_la_decision_et_dit_la_suite() {
    let db = base().await;
    let p = projet(&db).await;
    let (a, b) = divergentes();
    let posee = divergence::poser(&db, p, "A", "B", &horloge::comparer(&a, &b))
        .await
        .unwrap()
        .unwrap();

    let tranchee = divergence::trancher(&db, posee.sollicitation.id, "A")
        .await
        .unwrap();
    assert_eq!(tranchee.retenu, "A");
    assert!(tranchee.prochaine_action.contains("rejouer le journal"));
    assert!(
        tranchee.prochaine_action.contains("n'est pas effacé"),
        "ce que l'autre avait écrit doit être dit sauf : {}",
        tranchee.prochaine_action
    );

    // La décision est rangée en mémoire, comme toute réponse (S20) : la
    // prochaine divergence saura ce qui avait été choisi.
    assert_eq!(
        solo_core::memoire::lire(&db, p, divergence::CONCEPT).await.unwrap(),
        Some("A".to_string())
    );
    assert!(divergence::en_attente(&db, p).await.unwrap().is_empty());
    db.close().await;
}

/// Une seule question de divergence ouverte par projet (l'index unique de S20).
/// Sans lui, chaque tentative de synchronisation en empilerait une de plus, et
/// la liste deviendrait illisible — donc ignorée.
#[tokio::test]
async fn une_seule_question_de_divergence_a_la_fois() {
    let db = base().await;
    let p = projet(&db).await;
    let (a, b) = divergentes();
    let verdict = horloge::comparer(&a, &b);

    for _ in 0..5 {
        divergence::poser(&db, p, "A", "B", &verdict).await.unwrap();
    }
    assert_eq!(divergence::en_attente(&db, p).await.unwrap().len(), 1);
    db.close().await;
}

/// La question de divergence n'est **pas privilégiée** : elle passe par le
/// budget d'interruptions comme n'importe quelle autre demande (S40). Une
/// divergence n'est pas une urgence — rien n'est perdu, les deux versions
/// existent.
#[tokio::test]
async fn une_divergence_ne_court_circuite_pas_le_budget() {
    let db = base().await;
    let p = projet(&db).await;
    let (a, b) = divergentes();
    let posee = divergence::poser(&db, p, "A", "B", &horloge::comparer(&a, &b))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(posee.sollicitation.reportable, 1, "une divergence peut attendre");

    // Budget saturé ailleurs : la divergence attend son tour, comme les autres.
    let etat = solo_core::budget::etat(&db).await.unwrap();
    assert!(etat.en_attente >= 1, "elle entre dans la file commune");
    db.close().await;
}

// ── Ce qui n'existe pas, et c'est le contenu de la tâche ────────────────────

/// **Aucune machinerie de résolution.** Du code de fusion qui tourne trois fois
/// par an est du code faux qu'on découvrira au pire moment.
#[test]
fn aucune_fusion_automatique_n_est_ecrite() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/divergence.rs"),
    )
    .unwrap();
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("///"))
        .collect::<Vec<_>>()
        .join("\n");
    for machinerie in [
        "fn fusionner",
        "fn resoudre_automatiquement",
        "fn arbitrer",
        "dernier_ecrivain_gagne",
        "fn choisir_gagnant",
    ] {
        assert!(
            !production.contains(machinerie),
            "« {machinerie} » est exactement ce que l'idéation renonce à écrire"
        );
    }
}

/// Les trois autres relations n'ont **rien à demander** : elles se règlent par un
/// rejeu, qui n'exige aucune décision humaine. Interrompre quelqu'un pour lui
/// annoncer que tout va bien est la meilleure façon de lui apprendre à ignorer
/// les questions.
#[tokio::test]
async fn on_ne_pose_pas_de_question_quand_il_n_y_a_rien_a_demander() {
    let db = base().await;
    let p = projet(&db).await;

    let cas = [
        (horloge_de(&[("A", 5)]), horloge_de(&[("A", 5)])),
        (horloge_de(&[("A", 5)]), horloge_de(&[("A", 2)])),
        (horloge_de(&[("A", 2)]), horloge_de(&[("A", 5)])),
    ];
    for (a, b) in cas {
        let verdict = horloge::comparer(&a, &b);
        assert_ne!(verdict.relation, Relation::Divergentes);
        assert!(
            divergence::poser(&db, p, "A", "B", &verdict).await.unwrap().is_none(),
            "{:?} n'a rien à demander",
            verdict.relation
        );
    }
    assert!(divergence::en_attente(&db, p).await.unwrap().is_empty());
    db.close().await;
}

/// Trancher sans nommer de magasin est refusé : une divergence se tranche en
/// désignant celui qui fait foi, pas en cliquant « ok ».
#[tokio::test]
async fn trancher_sans_choisir_est_refuse() {
    let db = base().await;
    let p = projet(&db).await;
    let (a, b) = divergentes();
    let posee = divergence::poser(&db, p, "A", "B", &horloge::comparer(&a, &b))
        .await
        .unwrap()
        .unwrap();

    let erreur = divergence::trancher(&db, posee.sollicitation.id, "   ")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("aucun magasin retenu"), "{erreur}");
    assert_eq!(
        divergence::en_attente(&db, p).await.unwrap().len(),
        1,
        "la question reste ouverte"
    );
    db.close().await;
}

/// Le concept vient du **socle embarqué** (S23), pas d'un `INSERT` caché dans le
/// code : le vocabulaire dont l'outil a besoin pour lui-même se déclare comme le
/// reste, et se voit dans l'écran du vocabulaire.
#[tokio::test]
async fn le_concept_vient_du_socle() {
    let db = base().await;
    assert!(
        solo_core::concept::existe(&db, divergence::CONCEPT).await.unwrap(),
        "« {} » doit être déclaré par l'amorçage",
        divergence::CONCEPT
    );
    db.close().await;
}

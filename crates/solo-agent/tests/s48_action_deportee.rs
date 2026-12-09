//! Test de session **S48** — phase D, tâche `archi-action-deportee`.
//!
//! « Corriger la déclaration de capacités, qui n'offre qu'activer ou masquer.
//! Une action que l'appareil courant ne sait pas exécuter est **déposée en file**
//! à destination d'un agent capable, et la personne est prévenue à
//! l'aboutissement. **Le masquage devient l'exception**, réservé à ce qu'aucun
//! agent connu ne peut faire. Reste le coût réel du principe : **savoir quel
//! agent est capable et joignable**, sans quoi le déport ne promet que la mise
//! en attente. »
//!
//! La dernière phrase est celle qu'on aurait envie d'oublier, et c'est celle qui
//! décide si la fonctionnalité est honnête. Deux tests lui sont consacrés.

use solo_agent::capacites::Capacites;
use solo_agent::execution::{self, Demande, Sortie};
use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::deport::{self, Issue, NouvelAgent, ABOUTIE, EN_ATTENTE, PRISE};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s48_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un projet, une recette prête dont l'étape **exige le runner**.
async fn terrain(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let p = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Déport".into(),
            chemin: format!("/tmp/s48-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;

    for code in ["commande", "trace"] {
        concept::declarer(
            db,
            &NouveauConcept {
                code: code.into(),
                libelle: None,
                description: None,
                ordre: 0,
            },
        )
        .await
        .unwrap();
    }
    recette::declarer(
        db,
        &NouvelleRecette {
            code: "compiler".into(),
            libelle: None,
            description: None,
            produit: "trace".into(),
            classe: "court".into(),
            ingredients: vec![Ingredient {
                concept: "commande".into(),
                requis: true,
                ordre: 1,
            }],
            etapes: vec![Etape {
                ordre: 1,
                // `lancer-commande` exige la capacité `runner` (S18).
                verbe: "lancer-commande".into(),
                arguments: serde_json::json!({ "commande": "commande" }),
            }],
        },
    )
    .await
    .unwrap();
    memoire::noter(db, p, "commande", "echo bonjour", "saisie").await.unwrap();
    p
}

async fn agent_capable(db: &Db, uid: &str, nom: &str) {
    deport::declarer_agent(
        db,
        &NouvelAgent {
            uid: uid.into(),
            nom: nom.into(),
            deploiement: "machine".into(),
            capacites: vec!["runner".into(), "coffre".into(), "disque".into()],
        },
    )
    .await
    .unwrap();
    // **Déclarer n'est pas donner signe de vie** : on le manifeste à part.
    deport::signaler_presence(db, uid).await.unwrap();
}

/// Un agent déclaré mais **muet** : capable, injoignable.
async fn agent_muet(db: &Db, uid: &str, nom: &str) {
    deport::declarer_agent(
        db,
        &NouvelAgent {
            uid: uid.into(),
            nom: nom.into(),
            deploiement: "machine".into(),
            capacites: vec!["runner".into()],
        },
    )
    .await
    .unwrap();
}

fn demande(projet_id: i64) -> Demande {
    Demande {
        projet_id,
        code: "compiler".into(),
        confirme: true,
    }
}

// ── Les trois issues, dans l'ordre ──────────────────────────────────────────

/// Capable ici : rien à déporter. La première issue reste la première.
#[tokio::test]
async fn ce_qu_on_sait_faire_se_fait_ici() {
    let db = base().await;
    let p = terrain(&db).await;
    agent_capable(&db, "autre", "Portable").await;

    let sortie = execution::executer_ou_deporter(&db, &Capacites::machine(), &demande(p))
        .await
        .unwrap();
    assert!(matches!(sortie, Sortie::Faite(_)), "{sortie:?}");
    assert!(deport::file(&db, None).await.unwrap().is_empty(), "rien n'a été déposé");
    db.close().await;
}

/// **La troisième issue.** En ligne, le runner n'existe pas : l'action est
/// **déposée** à destination d'un agent capable, au lieu d'échouer.
#[tokio::test]
async fn ce_qu_on_ne_sait_pas_faire_part_en_file() {
    let db = base().await;
    let p = terrain(&db).await;
    agent_capable(&db, "poste-1", "Poste du dev").await;

    let sortie = execution::executer_ou_deporter(&db, &Capacites::en_ligne(), &demande(p))
        .await
        .unwrap();
    let Sortie::Deportee(action) = sortie else {
        panic!("attendu un déport, obtenu {sortie:?}");
    };
    assert_eq!(action.recette, "compiler");
    assert_eq!(action.capacite, "runner");
    assert_eq!(action.agent.as_deref(), Some("poste-1"));
    assert_eq!(action.statut, EN_ATTENTE);
    assert!(action.parce_que.contains("Poste du dev"), "{}", action.parce_que);

    // Avant cette session, la même demande **échouait** — c'était masquer sous
    // un autre nom.
    let erreur = execution::executer(&db, &Capacites::en_ligne(), &demande(p))
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("ne dispose pas"), "{erreur}");
    db.close().await;
}

/// **Le masquage devient l'exception** : il n'arrive que si *aucun agent connu*
/// n'en est capable, et il dit quoi faire pour en sortir.
#[tokio::test]
async fn le_masquage_est_l_exception() {
    let db = base().await;
    let p = terrain(&db).await;
    // Un agent connu, mais incapable de ce qu'on demande.
    deport::declarer_agent(
        &db,
        &NouvelAgent {
            uid: "serveur".into(),
            nom: "Serveur".into(),
            deploiement: "en-ligne".into(),
            capacites: vec![],
        },
    )
    .await
    .unwrap();

    let sortie = execution::executer_ou_deporter(&db, &Capacites::en_ligne(), &demande(p))
        .await
        .unwrap();
    let Sortie::Masquee { capacite, parce_que } = sortie else {
        panic!("attendu un masquage, obtenu {sortie:?}");
    };
    assert_eq!(capacite, "runner");
    assert!(parce_que.contains("aucun agent connu"), "{parce_que}");
    assert!(
        parce_que.contains("l'exception"),
        "le message doit dire que c'est l'exception : {parce_que}"
    );
    assert!(deport::file(&db, None).await.unwrap().is_empty());
    db.close().await;
}

// ── Le coût réel du principe ────────────────────────────────────────────────

/// « Savoir quel agent est **capable et joignable**. » Un agent qui n'a pas
/// donné signe de vie ne rend pas le déport impossible — il le rend incertain,
/// et le dépôt **le dit** au lieu de laisser croire que c'est parti.
#[tokio::test]
async fn un_agent_injoignable_ne_promet_que_la_mise_en_attente() {
    let db = base().await;
    let p = terrain(&db).await;
    // Déclaré, capable — et muet : il n'a jamais donné signe de vie.
    agent_muet(&db, "poste-1", "Poste du dev").await;
    assert!(!deport::joignable(&db, "poste-1").await.unwrap());

    let Sortie::Deportee(action) =
        execution::executer_ou_deporter(&db, &Capacites::en_ligne(), &demande(p))
            .await
            .unwrap()
    else {
        panic!("un agent injoignable reste un agent capable : on dépose quand même");
    };
    assert!(
        action.parce_que.contains("n'a pas donné"),
        "le dépôt doit dire la vérité : {}",
        action.parce_que
    );
    assert!(
        action.parce_que.contains("que la mise en attente"),
        "déposer en promettant est pire que refuser : {}",
        action.parce_que
    );
    db.close().await;
}

/// La fenêtre de joignabilité est une **constante déclarée** (S34) : calculée
/// sur les délais observés, elle s'allongerait à mesure que les agents
/// deviennent lents, jusqu'à déclarer joignable un agent éteint.
#[test]
fn la_fenetre_de_joignabilite_ne_se_calcule_pas() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../solo-core/src/deport.rs"),
    )
    .unwrap();
    assert!(source.contains("pub const FENETRE_JOIGNABLE_SECONDES: i64 = 300;"));
    let production: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//") && !l.trim_start().starts_with("///"))
        .collect::<Vec<_>>()
        .join("\n");
    for calcul in ["AVG(", "FENETRE_JOIGNABLE_SECONDES *", "FENETRE_JOIGNABLE_SECONDES +"] {
        assert!(!production.contains(calcul), "« {calcul} » ferait bouger la fenêtre");
    }
}

// ── La file, et la promesse d'être prévenu ──────────────────────────────────

/// Un agent prend ce qu'il sait faire, et **rien qui soit destiné à un autre** :
/// sinon deux agents se disputeraient la même action sans que rien ne les
/// départage.
#[tokio::test]
async fn un_agent_ne_prend_pas_le_travail_d_un_autre() {
    let db = base().await;
    let p = terrain(&db).await;
    agent_capable(&db, "poste-1", "Poste du dev").await;
    execution::executer_ou_deporter(&db, &Capacites::en_ligne(), &demande(p))
        .await
        .unwrap();

    assert!(
        deport::prendre(&db, "poste-2", &["runner"]).await.unwrap().is_none(),
        "l'action était destinée à poste-1"
    );
    let prise = deport::prendre(&db, "poste-1", &["runner"]).await.unwrap().unwrap();
    assert_eq!(prise.statut, PRISE);

    // Et une capacité qu'on n'a pas ne se prend pas non plus.
    assert!(deport::prendre(&db, "poste-1", &["coffre"]).await.unwrap().is_none());
    db.close().await;
}

/// « La personne est prévenue à l'aboutissement. » Terminer ne suffit pas : une
/// action finie dont personne ne sait rien ne vaut pas mieux qu'un échec.
#[tokio::test]
async fn une_action_aboutie_reste_a_annoncer_jusqu_a_ce_qu_on_annonce() {
    let db = base().await;
    let p = terrain(&db).await;
    agent_capable(&db, "poste-1", "Poste du dev").await;
    execution::executer_ou_deporter(&db, &Capacites::en_ligne(), &demande(p))
        .await
        .unwrap();
    let prise = deport::prendre(&db, "poste-1", &["runner"]).await.unwrap().unwrap();

    assert!(deport::a_annoncer(&db).await.unwrap().is_empty(), "rien de fini");

    let finie = deport::terminer(&db, prise.id, true, "bonjour").await.unwrap();
    assert_eq!(finie.statut, ABOUTIE);
    assert_eq!(finie.annoncee, 0, "finir n'est pas prévenir");

    let a_dire = deport::a_annoncer(&db).await.unwrap();
    assert_eq!(a_dire.len(), 1);
    assert_eq!(a_dire[0].resultat, "bonjour");

    deport::annoncer(&db, prise.id).await.unwrap();
    assert!(deport::a_annoncer(&db).await.unwrap().is_empty());
    db.close().await;
}

/// Un échec se raconte aussi : il entre dans la même file d'annonces. Prévenir
/// seulement en cas de succès laisserait croire qu'une action muette est encore
/// en cours.
#[tokio::test]
async fn un_echec_deporte_se_raconte_aussi() {
    let db = base().await;
    let p = terrain(&db).await;
    agent_capable(&db, "poste-1", "Poste du dev").await;
    execution::executer_ou_deporter(&db, &Capacites::en_ligne(), &demande(p))
        .await
        .unwrap();
    let prise = deport::prendre(&db, "poste-1", &["runner"]).await.unwrap().unwrap();
    deport::terminer(&db, prise.id, false, "commande introuvable").await.unwrap();

    let a_dire = deport::a_annoncer(&db).await.unwrap();
    assert_eq!(a_dire.len(), 1);
    assert_eq!(a_dire[0].statut, deport::ECHOUEE);
    db.close().await;
}

/// Déposer ce qu'on sait faire est **refusé** : ça ferait attendre une action
/// qui pouvait partir tout de suite.
#[tokio::test]
async fn on_ne_depose_pas_ce_qu_on_sait_faire() {
    let db = base().await;
    let p = terrain(&db).await;
    let erreur = deport::deposer(&db, p, "compiler", "runner", &Issue::FaireIci)
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("rien à déporter"), "{erreur}");
    db.close().await;
}

/// Ni la file de déport ni l'annuaire d'agents ne voyagent par le canal de
/// **synchronisation** (S41) : le déport a le sien, et un `dernier_contact`
/// transporté ferait déclarer joignable un agent qu'on n'a jamais vu.
#[test]
fn le_deport_ne_voyage_pas_par_la_synchronisation() {
    for table in ["action_deportee", "agent_connu"] {
        assert_eq!(
            solo_core::extraction::nature(table),
            Some(solo_core::extraction::Nature::Derive),
            "{table}"
        );
        assert!(!solo_core::extraction::perimetre().contains(&table));
    }
}

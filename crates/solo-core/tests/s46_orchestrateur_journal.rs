//! Test de session **S46** — phase D, tâche `archi-orchestrateur-journal`.
//!
//! « Brancher l'orchestrateur existant sur le journal, **à côté** de la demande
//! de l'utilisateur. Y loger les **deux gardes en un seul exemplaire** : un
//! élément dérivé ne redéclenche rien, et toute réaction conserve la trace de
//! son déclencheur. **La réaction part en file, l'écriture n'attend jamais.** »
//!
//! Quatre propriétés à tenir, et la plus importante n'est visible que si on
//! essaie de la casser : **une réaction qui écrit ne doit pas se relancer
//! elle-même**. Sans cette garde, l'outil tourne en rond tout seul, et le
//! symptôme (une recette qui s'exécute en boucle) ne ressemble pas du tout à sa
//! cause.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::declencheur::{self, NouveauDeclencheur};
use solo_core::journal;
use solo_core::magasin::{ElementCanonique, Magasin, MagasinSqlite};
use solo_core::orchestrateur::{self, ABANDONNEE, EN_ATTENTE, FAITE};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s46_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

struct Terrain {
    db: Db,
    projet_id: i64,
    projet_uid: String,
}

/// Un projet, deux concepts, une recette prête, un déclencheur qui la vise.
async fn terrain() -> Terrain {
    let db = base().await;
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let projet = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Orchestrateur".into(),
            chemin: format!("/tmp/s46p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap();

    for code in ["chemin-projet", "arbre-fichiers"] {
        concept::declarer(
            &db,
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
        &db,
        &NouvelleRecette {
            code: "scanner".into(),
            libelle: None,
            description: None,
            produit: "arbre-fichiers".into(),
            classe: "court".into(),
            ingredients: vec![Ingredient {
                concept: "chemin-projet".into(),
                requis: true,
                ordre: 1,
            }],
            etapes: vec![Etape {
                ordre: 1,
                verbe: "ingerer-projet".into(),
                arguments: serde_json::json!({}),
            }],
        },
    )
    .await
    .unwrap();

    // Le chemin est connu : la recette est donc prête, et le déclencheur
    // « recette-prete » sera satisfait.
    solo_core::memoire::noter(&db, projet.id, "chemin-projet", "/tmp/s46", "saisie")
        .await
        .unwrap();

    declencheur::declarer(
        &db,
        &NouveauDeclencheur {
            code: "scanner-quand-prete".into(),
            libelle: None,
            condition: "recette-prete".into(),
            sujet: "scanner".into(),
            recette: "scanner".into(),
        },
    )
    .await
    .unwrap();

    Terrain {
        db,
        projet_id: projet.id,
        projet_uid: projet.uid,
    }
}

fn element(uid: &str, projet_uid: &str) -> ElementCanonique {
    ElementCanonique {
        uid: uid.into(),
        projet_uid: projet_uid.into(),
        type_code: "note".into(),
        cle: Some(uid.into()),
        valeur: "\"x\"".into(),
        source: "test".into(),
    }
}

// ── La seconde entrée ───────────────────────────────────────────────────────

/// Un changement dans le journal réveille l'orchestrateur, qui **dépose** une
/// réaction. Personne ne l'a appelé : il est venu lire (S45).
#[tokio::test]
async fn un_changement_du_journal_depose_une_reaction() {
    let t = terrain().await;
    let m = MagasinSqlite::nouveau(&t.db);
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();

    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    assert!(passage.lus >= 1, "l'orchestrateur a lu le journal");
    assert_eq!(passage.deposees.len(), 1);
    assert_eq!(passage.deposees[0].recette, "scanner");
    assert_eq!(passage.deposees[0].statut, EN_ATTENTE);

    assert_eq!(
        orchestrateur::en_attente(&t.db, Some(t.projet_id)).await.unwrap().len(),
        1
    );
    t.db.close().await;
}

/// **La réaction part en file : l'écriture n'attend jamais.** `reagir` ne
/// déroule rien — il dépose. Exécuter dans la foulée ferait attendre l'écriture,
/// et cette attente grandirait avec le nombre de déclencheurs, c'est-à-dire au
/// moment où l'outil devient utile.
#[tokio::test]
async fn reagir_n_execute_rien() {
    let t = terrain().await;
    let m = MagasinSqlite::nouveau(&t.db);
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();
    orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();

    // Le produit de la recette n'a pas été écrit : rien n'a tourné.
    assert_eq!(
        solo_core::memoire::lire(&t.db, t.projet_id, "arbre-fichiers").await.unwrap(),
        None,
        "déposer n'est pas exécuter"
    );

    // Et le module ne connaît personne qui exécute.
    let source: String = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/orchestrateur.rs"),
    )
    .unwrap()
    .lines()
    .filter(|l| !l.trim_start().starts_with("//"))
    .collect::<Vec<_>>()
    .join("\n");
    for execution in ["executer", "runner", "Command", "lancer"] {
        assert!(
            !source.contains(execution),
            "« {execution} » ferait attendre l'écriture"
        );
    }
    t.db.close().await;
}

// ── Garde 1 : un élément dérivé ne redéclenche rien ─────────────────────────

/// **La garde qui empêche la boucle.** Une écriture d'origine `recette` est la
/// conséquence d'une réaction, pas un fait nouveau : la traiter comme tel ferait
/// tourner l'outil en rond tout seul.
#[tokio::test]
async fn une_ecriture_derivee_ne_redeclenche_rien() {
    let t = terrain().await;
    let m = MagasinSqlite::nouveau(&t.db);

    // Premier tour : une saisie humaine réveille l'orchestrateur.
    solo_core::memoire::noter(&t.db, t.projet_id, "chemin-projet", "/tmp/a", "saisie")
        .await
        .unwrap();
    let premier = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    assert_eq!(premier.deposees.len(), 1);
    assert_eq!(premier.ignores_derives, 0);

    // Second tour : c'est la recette qui a écrit. Rien ne doit repartir.
    solo_core::memoire::noter(
        &t.db,
        t.projet_id,
        "arbre-fichiers",
        "trois fichiers",
        "recette",
    )
    .await
    .unwrap();
    let second = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    assert_eq!(second.ignores_derives, 1, "l'écriture de la recette est écartée");
    assert!(second.deposees.is_empty(), "et rien ne repart");
    t.db.close().await;
}

/// La liste des origines dérivées vit **en un seul endroit**. Une seconde copie
/// divergerait, et la divergence ne se verrait que le jour où une boucle
/// s'emballe.
#[test]
fn les_deux_gardes_vivent_en_un_seul_exemplaire() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut porteurs = Vec::new();
    for entree in std::fs::read_dir(manifeste.join("src")).unwrap() {
        let chemin = entree.unwrap().path();
        if chemin.extension().is_some_and(|e| e == "rs") {
            let corps: String = std::fs::read_to_string(&chemin)
                .unwrap()
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            if corps.contains("ORIGINES_DERIVEES") {
                porteurs.push(chemin.file_name().unwrap().to_string_lossy().to_string());
            }
        }
    }
    assert_eq!(
        porteurs,
        vec!["orchestrateur.rs".to_string()],
        "la garde doit vivre en un seul exemplaire, pas en deux copies qui divergeront"
    );
}

// ── Garde 2 : toute réaction conserve la trace de son déclencheur ───────────

/// Sans la trace, on saurait qu'une recette a tourné toute seule sans jamais
/// pouvoir dire pourquoi — le genre de comportement qui fait désinstaller un
/// outil.
#[tokio::test]
async fn toute_reaction_conserve_la_trace_de_son_declencheur() {
    let t = terrain().await;
    let m = MagasinSqlite::nouveau(&t.db);
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();

    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    let r = &passage.deposees[0];
    assert_eq!(r.declencheur, "scanner-quand-prete");
    assert!(!r.parce_que.trim().is_empty(), "le « parce que » de S29 est conservé");
    assert!(r.rang > 0, "le rang de journal qui a réveillé est gardé");
    assert!(!r.sujet.trim().is_empty(), "et ce qui a changé aussi");
    t.db.close().await;
}

// ── Ce que la file garantit ─────────────────────────────────────────────────

/// Le curseur d'un abonné n'avance que sur accusé (S45) : le même rang peut donc
/// être relu. La réaction, elle, ne doit pas être déposée deux fois.
#[tokio::test]
async fn reagir_deux_fois_ne_depose_pas_deux_reactions() {
    let t = terrain().await;
    let m = MagasinSqlite::nouveau(&t.db);
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();

    orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    // Rien de neuf : le curseur a été accusé, il n'y a plus rien à lire.
    let second = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    assert_eq!(second.lus, 0);
    assert!(second.deposees.is_empty());
    assert_eq!(
        orchestrateur::en_attente(&t.db, Some(t.projet_id)).await.unwrap().len(),
        1
    );
    t.db.close().await;
}

/// Une réaction se **clôt**, elle ne disparaît pas : la trace de ce qui a été
/// déclenché, et de ce qu'on a renoncé à faire, vaut au moins autant que la file.
#[tokio::test]
async fn une_reaction_se_clot_sans_disparaitre() {
    let t = terrain().await;
    let m = MagasinSqlite::nouveau(&t.db);
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();
    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    let id = passage.deposees[0].id;

    let close = orchestrateur::clore(&t.db, id, FAITE).await.unwrap();
    assert_eq!(close.statut, FAITE);
    assert!(orchestrateur::en_attente(&t.db, Some(t.projet_id)).await.unwrap().is_empty());
    assert!(
        orchestrateur::obtenir(&t.db, id).await.unwrap().is_some(),
        "la ligne reste : on ne perd pas la trace"
    );

    let erreur = orchestrateur::clore(&t.db, id, "oubliee")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("statut de clôture inconnu"), "{erreur}");
    assert!(erreur.contains(ABANDONNEE), "le refus doit lister les deux issues");
    t.db.close().await;
}

/// L'orchestrateur lit le journal **par son propre abonnement** (S45), distinct
/// de tous les autres : l'interface peut avoir tout vu sans que l'orchestrateur
/// ait rien traité.
#[tokio::test]
async fn l_orchestrateur_a_son_propre_curseur() {
    let t = terrain().await;
    let m = MagasinSqlite::nouveau(&t.db);
    journal::s_abonner(&t.db, &m, "interface", journal::Depart::Origine)
        .await
        .unwrap();
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();

    orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();

    let abonnes = journal::abonnes(&t.db).await.unwrap();
    let orch = abonnes.iter().find(|a| a.nom == orchestrateur::ABONNE).unwrap();
    let interface = abonnes.iter().find(|a| a.nom == "interface").unwrap();
    assert!(orch.rang > 0, "l'orchestrateur a avancé");
    assert_eq!(interface.rang, 0, "l'interface n'a rien lu, et n'a rien perdu");
    t.db.close().await;
}

/// Une file d'attente **ne voyage pas** (S41) : l'autre machine a son propre
/// journal et refera ses propres réactions.
#[test]
fn la_file_de_reactions_ne_voyage_pas() {
    assert_eq!(
        solo_core::extraction::nature("reaction"),
        Some(solo_core::extraction::Nature::Derive)
    );
    assert!(!solo_core::extraction::perimetre().contains(&"reaction"));
}

//! Test de session **S24** — phase D, tâche `archi-recette-fournisseur`.
//!
//! « Ajouter la recette à la liste des fournisseurs possibles d'un ingrédient,
//! aux côtés du magasin, de la question et du calcul. **Toute la composition en
//! découle, sans machinerie supplémentaire** — à la seule condition que chaque
//! recette déclare son produit en vocabulaire contrôlé, faute de quoi elle reste
//! invisible. »
//!
//! L'attendu du workflow : **« une recette en nourrit une autre — composition
//! sur 2 étages »**, et son intérêt déclaré : *« le demandeur ignore s'il
//! obtient une valeur stockée, une recette, une question ou un calcul »*.
//!
//! La composition n'ajoute donc aucun mécanisme : elle **découle** de la table
//! de routage de S17. Ce fichier vérifie qu'elle en découle vraiment — et
//! qu'elle s'arrête, ce qui est la moitié qu'on oublie.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment, NouveauFournisseur, PROFONDEUR_MAX};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s24_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Composition".into(),
            chemin: format!("/tmp/s24-{n}"),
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

/// Une recette qui produit `produit` à partir de `exige`.
async fn recette_de(db: &Db, code: &str, produit: &str, exige: &[&str]) {
    recette::declarer(
        db,
        &NouvelleRecette {
            code: code.into(),
            libelle: None,
            description: None,
            produit: produit.into(),
            ingredients: exige
                .iter()
                .enumerate()
                .map(|(i, c)| Ingredient {
                    concept: (*c).into(),
                    requis: true,
                    ordre: i as i64 + 1,
                })
                .collect(),
            etapes: vec![],
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
}

/// Déclare qu'une recette sait produire ce concept — le geste qui fait d'elle un
/// fournisseur.
async fn voie_recette(db: &Db, concept: &str, code_recette: &str) {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: "recette".into(),
            cible: Some(code_recette.into()),
            cout_machine: 1,
            cout_attention: 0,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();
}

/// La **même** voie, écrite directement en base.
///
/// Depuis S25 (`archi-escalier-garde`), déclarer une voie qui crée un cycle ou
/// une chaîne trop longue est **refusé à l'écriture** : les deux tests
/// ci-dessous ne peuvent donc plus construire leur décor par l'API. Ils passent
/// par la base, et c'est exactement ce qu'ils doivent tester — la borne au
/// **calcul** protège une base qui contient déjà un tel graphe : écrite avant
/// S25, modifiée à la main, ou arrivée par une synchronisation.
///
/// Deux gardes qui se recouvrent, ce n'est pas une redondance : c'est ce qui
/// fait qu'aucune des deux n'est un point unique de défaillance.
async fn voie_recette_en_base(db: &Db, concept: &str, code_recette: &str) {
    sqlx::query(
        "INSERT INTO fournisseur (uid, concept, genre, cible, cout_machine, cout_attention)          VALUES (?, ?, 'recette', ?, 1, 0)",
    )
    .bind(solo_core::identite::nouvel_uid())
    .bind(concept)
    .bind(code_recette)
    .execute(db)
    .await
    .unwrap();
}

async fn voie_question(db: &Db, concept: &str) {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: "question".into(),
            cible: None,
            cout_machine: 0,
            cout_attention: 2,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();
}

// ── Composition sur deux étages ─────────────────────────────────────────────

/// `livrer` a besoin de `binaire`, que `construire` sait produire à partir de
/// `sources`. Le plan de `livrer` doit **contenir** celui de `construire`.
#[tokio::test]
async fn une_recette_en_nourrit_une_autre() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["sources", "binaire", "livraison"]).await;

    recette_de(&db, "construire", "binaire", &["sources"]).await;
    recette_de(&db, "livrer", "livraison", &["binaire"]).await;
    voie_recette(&db, "binaire", "construire").await;
    voie_question(&db, "sources").await;

    let plan = fournisseur::plan(&db, p, "livrer", Moment::Repos).await.unwrap();
    assert!(!plan.tronque);

    let piste = &plan.pistes[0];
    assert_eq!(piste.concept, "binaire");
    assert_eq!(piste.voies[0].genre, "recette");

    // L'étage du dessous, déplié : le demandeur n'a rien eu à faire pour ça.
    let sous = piste.sous_plan.as_ref().expect("la recette doit être dépliée");
    assert_eq!(sous.recette, "construire");
    assert_eq!(sous.pistes[0].concept, "sources");
    assert_eq!(sous.pistes[0].voies[0].genre, "question");
    db.close().await;
}

/// « Le demandeur ignore s'il obtient une valeur stockée, une recette, une
/// question ou un calcul. » Dès que le sous-produit est connu, la composition
/// **disparaît** — sans que rien n'ait été redéclaré.
#[tokio::test]
async fn la_composition_s_efface_quand_la_valeur_est_connue() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["sources", "binaire", "livraison"]).await;
    recette_de(&db, "construire", "binaire", &["sources"]).await;
    recette_de(&db, "livrer", "livraison", &["binaire"]).await;
    voie_recette(&db, "binaire", "construire").await;

    assert!(fournisseur::plan(&db, p, "livrer", Moment::Repos)
        .await
        .unwrap()
        .pistes[0]
        .sous_plan
        .is_some());

    memoire::noter(&db, p, "binaire", "solo.exe", "calcul").await.unwrap();
    let plan = fournisseur::plan(&db, p, "livrer", Moment::Repos).await.unwrap();
    assert!(plan.prete);
    assert!(plan.pistes[0].connu);
    assert!(plan.pistes[0].sous_plan.is_none(), "plus rien à composer");
    db.close().await;
}

/// Une recette **invisible** ne compose pas : c'est le blocage que l'idéation
/// signale — « à la seule condition que chaque recette déclare son produit ».
/// Ici la recette existe, mais personne n'a déclaré qu'elle produisait
/// l'ingrédient : rien ne se déplie.
#[tokio::test]
async fn sans_voie_declaree_une_recette_reste_invisible() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["sources", "binaire", "livraison"]).await;
    recette_de(&db, "construire", "binaire", &["sources"]).await;
    recette_de(&db, "livrer", "livraison", &["binaire"]).await;
    // …mais aucune voie « recette » pour `binaire`.

    let plan = fournisseur::plan(&db, p, "livrer", Moment::Repos).await.unwrap();
    assert!(plan.pistes[0].sous_plan.is_none());
    assert_eq!(plan.impasses, vec!["binaire"]);
    db.close().await;
}

// ── …et ça s'arrête ─────────────────────────────────────────────────────────

/// Un cycle — A a besoin de B, B a besoin de A — ne doit pas se découvrir en
/// tournant indéfiniment.
#[tokio::test]
async fn un_cycle_est_arrete_et_signale() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["a", "b"]).await;
    recette_de(&db, "faire-a", "a", &["b"]).await;
    recette_de(&db, "faire-b", "b", &["a"]).await;
    voie_recette_en_base(&db, "a", "faire-a").await;
    voie_recette_en_base(&db, "b", "faire-b").await;

    let plan = fournisseur::plan(&db, p, "faire-a", Moment::Repos).await.unwrap();
    assert!(plan.tronque, "un plan tronqué doit le dire");
    db.close().await;
}

/// La profondeur est bornée : trois étages à trois ingrédients feraient
/// vingt-sept résolutions, et un diagnostic impraticable.
#[tokio::test]
async fn la_profondeur_est_bornee() {
    let db = base().await;
    let p = projet(&db).await;

    // Une chaîne plus longue que la borne : c0 ← c1 ← c2 ← … ← c6.
    let codes: Vec<String> = (0..=6).map(|i| format!("c{i}")).collect();
    let refs: Vec<&str> = codes.iter().map(String::as_str).collect();
    declarer(&db, &refs).await;
    for i in 0..6 {
        recette_de(&db, &format!("r{i}"), &codes[i], &[&codes[i + 1]]).await;
        voie_recette_en_base(&db, &codes[i], &format!("r{i}")).await;
    }

    let plan = fournisseur::plan(&db, p, "r0", Moment::Repos).await.unwrap();
    assert!(plan.tronque, "au-delà de la borne, le plan doit se dire tronqué");

    // …et la profondeur réelle ne dépasse pas la borne.
    let mut profondeur = 0;
    let mut courant = plan.pistes[0].sous_plan.clone();
    while let Some(sous) = courant {
        profondeur += 1;
        courant = sous.pistes.first().and_then(|p| p.sous_plan.clone());
    }
    assert!(
        profondeur <= PROFONDEUR_MAX,
        "profondeur {profondeur} au-delà de {PROFONDEUR_MAX}"
    );
    db.close().await;
}

/// Une chaîne courte n'est **pas** tronquée : la borne ne doit pas gêner les cas
/// normaux, sinon on la contournerait.
#[tokio::test]
async fn une_chaine_courte_se_deplie_entierement() {
    let db = base().await;
    let p = projet(&db).await;
    declarer(&db, &["a", "b", "c"]).await;
    recette_de(&db, "faire-a", "a", &["b"]).await;
    recette_de(&db, "faire-b", "b", &["c"]).await;
    voie_recette(&db, "a", "faire-a").await;
    voie_recette(&db, "b", "faire-b").await;
    voie_question(&db, "c").await;

    let plan = fournisseur::plan(&db, p, "faire-a", Moment::Repos).await.unwrap();
    assert!(!plan.tronque);
    let etage2 = plan.pistes[0].sous_plan.as_ref().unwrap();
    assert_eq!(etage2.recette, "faire-b");
    assert_eq!(etage2.pistes[0].voies[0].genre, "question");
    db.close().await;
}

/// Le socle embarqué compose déjà : `script-lancement` est produit par
/// `preparer-lancement`. Vérifier sur les données réelles évite un test qui ne
/// prouve que la mécanique de son propre décor.
#[tokio::test]
async fn le_socle_embarque_compose_deja() {
    let db = base().await;
    solo_core::socle::amorcer(&db).await.unwrap();
    let p = projet(&db).await;

    let productrices = recette::productrices_de(&db, "script-lancement").await.unwrap();
    assert_eq!(productrices[0].recette.code, "preparer-lancement");

    // Et le plan de cette recette ne se déplie pas sur elle-même.
    let plan = fournisseur::plan(&db, p, "preparer-lancement", Moment::Repos)
        .await
        .unwrap();
    assert!(!plan.tronque);
    db.close().await;
}

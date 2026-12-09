//! Test de session **S27** — phase D, tâche `archi-signature-recette`.
//!
//! « Calculer la signature d'une recette — ingrédients, produit, verbes — et
//! signaler deux signatures identiques comme **quasi-doublon**. Produire les
//! observations calculables. »
//!
//! S15 avait traité la duplication du **vocabulaire** (deux concepts pour la
//! même chose). Reste celle des **recettes** : deux enchaînements identiques
//! sous deux noms, que nul contrôle de nom ne peut voir.
//!
//! L'idéation prévient : la signature *« n'attrape pas tout, mais attrape les
//! vrais cas »*. Ce fichier vérifie les deux moitiés — ce qu'elle attrape, et ce
//! qu'elle laisse passer **sans se tromper**.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, NouveauFournisseur};
use solo_core::observation::{self, INGREDIENT_SANS_FOURNISSEUR, QUASI_DOUBLON};
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s27_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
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

fn ingredient(concept: &str, requis: bool, ordre: i64) -> Ingredient {
    Ingredient {
        concept: concept.into(),
        requis,
        ordre,
    }
}

async fn recette_de(
    db: &Db,
    code: &str,
    produit: &str,
    ingredients: Vec<Ingredient>,
    verbes: &[&str],
) {
    recette::declarer(
        db,
        &NouvelleRecette {
            code: code.into(),
            libelle: None,
            description: None,
            produit: produit.into(),
            ingredients,
            etapes: verbes
                .iter()
                .enumerate()
                .map(|(i, v)| Etape {
                    verbe: (*v).into(),
                    arguments: serde_json::json!({}),
                    ordre: i as i64 + 1,
                })
                .collect(),
            classe: "court".into(),
        },
    )
    .await
    .unwrap();
}

async fn signature_de(db: &Db, code: &str) -> String {
    observation::signature(&recette::obtenir(db, code).await.unwrap().unwrap())
}

// ── Ce que la signature attrape ─────────────────────────────────────────────

#[tokio::test]
async fn deux_recettes_identiques_sous_deux_noms_sont_signalees() {
    let db = base().await;
    declarer(&db, &["a", "b", "produit"]).await;
    recette_de(
        &db,
        "faire",
        "produit",
        vec![ingredient("a", true, 1), ingredient("b", true, 2)],
        &["noter-valeur"],
    )
    .await;
    recette_de(
        &db,
        "refaire",
        "produit",
        vec![ingredient("a", true, 1), ingredient("b", true, 2)],
        &["noter-valeur"],
    )
    .await;

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.quasi_doublons, 2, "les deux doivent être signalées");

    let obs = observation::lister(&db).await.unwrap();
    let doublon = obs
        .iter()
        .find(|o| o.genre == QUASI_DOUBLON && o.sujet == "faire")
        .unwrap();
    // Le détail nomme l'autre : sans ça, on sait qu'il y a un doublon sans
    // savoir de quoi.
    assert!(doublon.detail.contains("refaire"), "{}", doublon.detail);
    assert!(doublon.detail.contains("personne ne trouvera"));
    db.close().await;
}

/// L'**ordre des ingrédients** ne change pas ce que fait une recette : deux
/// recettes qui exigent les mêmes choses dans un ordre différent sont des
/// doublons.
#[tokio::test]
async fn l_ordre_des_ingredients_ne_distingue_pas_deux_recettes() {
    let db = base().await;
    declarer(&db, &["a", "b", "produit"]).await;
    recette_de(
        &db,
        "faire",
        "produit",
        vec![ingredient("a", true, 1), ingredient("b", true, 2)],
        &["noter-valeur"],
    )
    .await;
    recette_de(
        &db,
        "refaire",
        "produit",
        vec![ingredient("b", true, 1), ingredient("a", true, 2)],
        &["noter-valeur"],
    )
    .await;

    assert_eq!(signature_de(&db, "faire").await, signature_de(&db, "refaire").await);
    db.close().await;
}

// ── Ce qu'elle laisse passer, à juste titre ─────────────────────────────────

/// L'**ordre des verbes**, lui, fait partie de la recette : créer le dossier
/// puis lancer n'est pas lancer puis créer le dossier.
#[tokio::test]
async fn l_ordre_des_verbes_distingue_deux_recettes() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_de(
        &db,
        "ordre-un",
        "produit",
        vec![ingredient("a", true, 1)],
        &["creer-dossier", "lancer-commande"],
    )
    .await;
    recette_de(
        &db,
        "ordre-deux",
        "produit",
        vec![ingredient("a", true, 1)],
        &["lancer-commande", "creer-dossier"],
    )
    .await;

    assert_ne!(
        signature_de(&db, "ordre-un").await,
        signature_de(&db, "ordre-deux").await
    );
    assert_eq!(observation::auditer(&db).await.unwrap().quasi_doublons, 0);
    db.close().await;
}

/// Exiger une chose ou la souhaiter n'est pas la même recette : l'une refuse de
/// démarrer sans, l'autre s'en passe.
#[tokio::test]
async fn requis_et_facultatif_ne_donnent_pas_la_meme_signature() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_de(&db, "exigeante", "produit", vec![ingredient("a", true, 1)], &[]).await;
    recette_de(&db, "souple", "produit", vec![ingredient("a", false, 1)], &[]).await;

    assert_ne!(
        signature_de(&db, "exigeante").await,
        signature_de(&db, "souple").await
    );
    db.close().await;
}

#[tokio::test]
async fn deux_produits_differents_ne_sont_jamais_doublons() {
    let db = base().await;
    declarer(&db, &["a", "p1", "p2"]).await;
    recette_de(&db, "vers-un", "p1", vec![ingredient("a", true, 1)], &[]).await;
    recette_de(&db, "vers-deux", "p2", vec![ingredient("a", true, 1)], &[]).await;

    assert_eq!(observation::auditer(&db).await.unwrap().quasi_doublons, 0);
    db.close().await;
}

// ── L'ingrédient que personne ne sait livrer ────────────────────────────────

#[tokio::test]
async fn un_ingredient_sans_aucune_voie_reclame_un_fournisseur() {
    let db = base().await;
    declarer(&db, &["connu", "orphelin", "produit"]).await;
    recette_de(
        &db,
        "faire",
        "produit",
        vec![ingredient("connu", true, 1), ingredient("orphelin", true, 2)],
        &[],
    )
    .await;
    fournisseur::declarer(
        &db,
        &NouveauFournisseur {
            concept: "connu".into(),
            genre: "question".into(),
            cible: None,
            cout_machine: 0,
            cout_attention: 1,
            reportable: true,
            regroupable: true,
            moment_opportun: None,
            reversible: false,
        },
    )
    .await
    .unwrap();

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.ingredients_sans_fournisseur, 1);

    let obs = observation::lister(&db).await.unwrap();
    let o = obs
        .iter()
        .find(|o| o.genre == INGREDIENT_SANS_FOURNISSEUR)
        .unwrap();
    assert_eq!(o.sujet, "orphelin");
    assert!(o.detail.contains("une question suffit"), "{}", o.detail);
    db.close().await;
}

// ── Un audit qu'on peut relancer ────────────────────────────────────────────

/// Corriger doit faire disparaître l'observation : une liste qui ne se vide
/// jamais cesse d'être lue, et le bénéfice avec.
#[tokio::test]
async fn corriger_efface_l_observation() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_de(&db, "faire", "produit", vec![ingredient("a", true, 1)], &[]).await;
    recette_de(&db, "refaire", "produit", vec![ingredient("a", true, 1)], &[]).await;
    assert_eq!(observation::auditer(&db).await.unwrap().quasi_doublons, 2);

    recette::retirer(&db, "refaire").await.unwrap();
    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.quasi_doublons, 0);
    assert!(observation::lister(&db)
        .await
        .unwrap()
        .iter()
        .all(|o| o.genre != QUASI_DOUBLON));
    db.close().await;
}

#[tokio::test]
async fn auditer_dix_fois_ne_multiplie_pas_les_observations() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_de(&db, "faire", "produit", vec![ingredient("a", true, 1)], &[]).await;
    recette_de(&db, "refaire", "produit", vec![ingredient("a", true, 1)], &[]).await;

    for _ in 0..10 {
        observation::auditer(&db).await.unwrap();
    }
    assert_eq!(observation::lister(&db).await.unwrap().len(), 2 + 1);
    db.close().await;
}

/// L'audit passe sur les **vraies** déclarations livrées : le socle ne doit
/// contenir ni doublon, ni ingrédient orphelin. C'est le seul test qui vérifie
/// ce qu'on livre, et pas ce qu'on fabrique pour l'occasion.
#[tokio::test]
async fn le_socle_embarque_passe_son_propre_audit() {
    let db = base().await;
    solo_core::socle::amorcer(&db).await.unwrap();

    let audit = observation::auditer(&db).await.unwrap();
    assert_eq!(audit.quasi_doublons, 0, "le socle contient deux recettes jumelles");
    assert_eq!(
        audit.ingredients_sans_fournisseur, 0,
        "le socle exige quelque chose que personne ne sait livrer : {:?}",
        observation::lister(&db).await.unwrap()
    );
    db.close().await;
}

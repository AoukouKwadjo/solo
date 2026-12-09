//! Test de session **S28** — phase D, tâche `archi-analyse-impact`.
//!
//! « Répondre par parcours du graphe à la seule question qui compte avant de
//! toucher à une déclaration : **combien** d'autres en dépendent, et
//! **lesquelles**. C'est ce qui rend une suppression envisageable au lieu d'être
//! repoussée indéfiniment par prudence. »
//!
//! L'Ishikawa `archi-derive-declarative` range « peur de supprimer » parmi les
//! causes d'accumulation, avec un seul enfant : *« sans analyse d'impact, retirer
//! paraît risqué »*. Ce fichier vérifie donc surtout **deux** choses :
//!
//! - qu'on voit tout ce qui dépend (sinon on supprime en croyant savoir) ;
//! - qu'on voit **zéro** quand rien ne dépend (sinon on ne supprime jamais).
//!
//! La seconde est celle qui débloque, et c'est celle qu'on oublie de tester.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, NouveauFournisseur};
use solo_core::impact::{self, CONCEPT, RECETTE, VERBE};
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s28_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db, nom: &str) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: nom.into(),
            chemin: format!("/tmp/s28-{nom}-{n}"),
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

async fn recette_de(db: &Db, code: &str, produit: &str, exige: &[&str], verbes: &[&str]) {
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

async fn voie(db: &Db, concept: &str, genre: &str, cible: Option<&str>) {
    fournisseur::declarer(
        db,
        &NouveauFournisseur {
            concept: concept.into(),
            genre: genre.into(),
            cible: cible.map(str::to_string),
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

// ── Ce qui dépend d'un concept ──────────────────────────────────────────────

#[tokio::test]
async fn un_concept_montre_tout_ce_qui_en_depend() {
    let db = base().await;
    let p = projet(&db, "alpha").await;
    declarer(&db, &["cle", "produit", "autre"]).await;
    recette_de(&db, "utilise", "produit", &["cle"], &[]).await;
    recette_de(&db, "produit-la-cle", "cle", &["autre"], &[]).await;
    voie(&db, "cle", "question", None).await;
    memoire::noter(&db, p, "cle", "\"valeur\"", "saisie").await.unwrap();

    let i = impact::analyser(&db, CONCEPT, "cle").await.unwrap();
    assert!(i.existe);
    assert!(!i.retirable());
    assert_eq!(i.total(), 4, "recette qui l'exige, recette qui le produit, voie, mémoire");

    // Chaque dépendance dit **à quel titre** : sans ça, il faut rouvrir la base
    // pour comprendre pourquoi une ligne est là.
    let titres: Vec<&str> = i.dependants.iter().map(|d| d.comment.as_str()).collect();
    assert!(titres.iter().any(|t| t.contains("l'exige comme ingrédient")));
    assert!(titres.iter().any(|t| t.contains("le produit")));
    assert!(titres.iter().any(|t| t.contains("sait le livrer")));
    assert!(titres.iter().any(|t| t.contains("deviendrait illisible")));
    db.close().await;
}

/// **Le test qui débloque.** Un concept dont rien ne dépend est retirable, et le
/// dire est tout l'objet de la tâche : sans réponse, on ne supprime jamais.
#[tokio::test]
async fn un_concept_dont_rien_ne_depend_est_retirable() {
    let db = base().await;
    declarer(&db, &["orphelin", "utilise", "produit"]).await;
    recette_de(&db, "r", "produit", &["utilise"], &[]).await;

    let i = impact::analyser(&db, CONCEPT, "orphelin").await.unwrap();
    assert!(i.existe);
    assert!(i.retirable(), "rien ne dépend de lui : {:?}", i.dependants);
    assert_eq!(i.total(), 0);
    db.close().await;
}

/// La mémoire compte : supprimer un concept rendrait illisibles les valeurs
/// rangées sous lui. C'est la dépendance qu'on oublie, parce qu'elle n'est pas
/// une déclaration.
#[tokio::test]
async fn les_valeurs_en_memoire_comptent_comme_dependances() {
    let db = base().await;
    let a = projet(&db, "alpha").await;
    let b = projet(&db, "beta").await;
    declarer(&db, &["mesure"]).await;
    memoire::noter(&db, a, "mesure", "\"1\"", "saisie").await.unwrap();
    memoire::noter(&db, b, "mesure", "\"2\"", "saisie").await.unwrap();

    let i = impact::analyser(&db, CONCEPT, "mesure").await.unwrap();
    assert_eq!(i.total(), 2, "un par projet qui a une valeur");
    assert!(i.dependants.iter().all(|d| d.genre == "memoire"));
    // Les projets sont **nommés** : « 2 projets » n'aide pas à décider.
    let codes: Vec<&str> = i.dependants.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.contains(&"alpha") && codes.contains(&"beta"));
    db.close().await;
}

// ── Ce qui dépend d'une recette ─────────────────────────────────────────────

#[tokio::test]
async fn une_recette_montre_qui_compte_sur_elle() {
    let db = base().await;
    declarer(&db, &["sources", "binaire", "livraison"]).await;
    recette_de(&db, "construire", "binaire", &["sources"], &[]).await;
    recette_de(&db, "livrer", "livraison", &["binaire"], &[]).await;
    voie(&db, "binaire", "recette", Some("construire")).await;

    let i = impact::analyser(&db, RECETTE, "construire").await.unwrap();
    assert!(!i.retirable());
    let titres: Vec<&str> = i.dependants.iter().map(|d| d.comment.as_str()).collect();
    // Deux étages : la voie qui la désigne, et la recette qui compte dessus.
    assert!(titres.iter().any(|t| t.contains("déclarée comme voie")));
    assert!(titres
        .iter()
        .any(|t| t.contains("compte sur elle pour un de ses ingrédients")));
    db.close().await;
}

#[tokio::test]
async fn une_recette_que_personne_ne_declare_est_retirable() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_de(&db, "isolee", "produit", &["a"], &[]).await;

    let i = impact::analyser(&db, RECETTE, "isolee").await.unwrap();
    assert!(i.retirable(), "{:?}", i.dependants);
    db.close().await;
}

// ── Ce qui dépend d'un verbe ────────────────────────────────────────────────

/// Un verbe ne se supprime que par du code relu (S18) — raison de plus pour
/// savoir ce qu'on casserait avant de toucher au tableau `const`.
#[tokio::test]
async fn un_verbe_montre_les_recettes_qui_l_enchainent() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_de(&db, "note", "produit", &["a"], &["noter-valeur"]).await;

    let i = impact::analyser(&db, VERBE, "noter-valeur").await.unwrap();
    assert!(i.existe);
    assert_eq!(i.total(), 1);
    assert_eq!(i.dependants[0].code, "note");
    assert!(i.dependants[0].comment.contains("l'enchaîne dans une étape"));

    // Un verbe que personne n'emploie : rien ne casserait.
    let inutilise = impact::analyser(&db, VERBE, "ouvrir-chemin").await.unwrap();
    assert!(inutilise.existe && inutilise.retirable());
    db.close().await;
}

// ── Les cas limites ─────────────────────────────────────────────────────────

/// Analyser un code inexistant est probablement une faute de frappe : le dire
/// vaut mieux que rendre « 0 dépendance », qui donnerait l'illusion d'un feu
/// vert.
#[tokio::test]
async fn un_sujet_inexistant_le_dit_au_lieu_de_rendre_zero() {
    let db = base().await;
    let i = impact::analyser(&db, CONCEPT, "jamais-declare").await.unwrap();
    assert!(!i.existe);
    assert_eq!(i.total(), 0);
    db.close().await;
}

#[tokio::test]
async fn un_genre_inconnu_est_une_erreur_lisible() {
    let db = base().await;
    let erreur = impact::analyser(&db, "planete", "mars")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("planete"), "{erreur}");
    assert!(erreur.contains("concept"), "les genres acceptés doivent être proposés");
    db.close().await;
}

/// Sur les déclarations réellement livrées : `chemin-projet` est le concept le
/// plus employé du socle, il ne doit pas paraître retirable.
#[tokio::test]
async fn le_socle_embarque_montre_ses_dependances() {
    let db = base().await;
    solo_core::socle::amorcer(&db).await.unwrap();

    let i = impact::analyser(&db, CONCEPT, "chemin-projet").await.unwrap();
    assert!(i.existe);
    assert!(
        i.total() >= 3,
        "chemin-projet est exigé par les deux recettes et livré par une voie : {:?}",
        i.dependants
    );

    let r = impact::analyser(&db, RECETTE, "preparer-lancement").await.unwrap();
    assert!(!r.retirable(), "une voie du socle la désigne");
    db.close().await;
}

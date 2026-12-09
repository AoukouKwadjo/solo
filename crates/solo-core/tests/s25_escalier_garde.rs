//! Test de session **S25** — phase D, tâche `archi-escalier-garde`.
//!
//! « Borner la récursion des recettes composites et la vérifier **par parcours
//! du graphe au moment de l'écriture**. La profondeur multiplie le coût et rend
//! le diagnostic impraticable ; une chaîne trop longue signale presque toujours
//! une recette qui fait deux choses au lieu d'une. »
//!
//! S24 bornait déjà la composition **au calcul du plan**. La différence tient en
//! un mot : **quand**. Au calcul, on apprend qu'un plan est tronqué — sans
//! savoir laquelle des cinq déclarations est de trop, ni depuis combien de temps.
//! À l'écriture, c'est la déclaration fautive elle-même qui est refusée, et le
//! message nomme la chaîne entière.

use solo_core::composition::{self, PROFONDEUR_MAX};
use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, NouveauFournisseur};
use solo_core::recette::{self, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s25_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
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

async fn recette_de(db: &Db, code: &str, produit: &str, exige: &[&str]) -> solo_core::error::AppResult<()> {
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
    .map(|_| ())
}

async fn voie_recette(
    db: &Db,
    concept: &str,
    code_recette: &str,
) -> solo_core::error::AppResult<()> {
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
    .map(|_| ())
}

/// Une chaîne de `n` **étages** : `r0 → r1 → … → rn`. Chaque recette `ri`
/// produit `ci` et exige `c(i+1)`, et une voie déclare que `ci` s'obtient par
/// `ri` — c'est cette voie qui crée l'étage.
async fn chaine(db: &Db, n: usize) -> solo_core::error::AppResult<()> {
    let codes: Vec<String> = (0..=n + 1).map(|i| format!("c{i}")).collect();
    let refs: Vec<&str> = codes.iter().map(String::as_str).collect();
    declarer(db, &refs).await;
    // Du bas vers le haut : chaque voie est déclarée quand sa recette existe.
    for i in (0..=n).rev() {
        recette_de(db, &format!("r{i}"), &codes[i], &[&codes[i + 1]]).await?;
        voie_recette(db, &codes[i], &format!("r{i}")).await?;
    }
    Ok(())
}

// ── Le refus, à l'écriture ──────────────────────────────────────────────────

#[tokio::test]
async fn une_chaine_dans_la_borne_est_acceptee() {
    let db = base().await;
    // 3 étages exactement : la borne ne doit pas gêner les cas normaux, sinon
    // on la contourne.
    assert!(chaine(&db, PROFONDEUR_MAX).await.is_ok());
    let analyse = composition::analyser(&db, "r0").await.unwrap();
    assert_eq!(analyse.profondeur, PROFONDEUR_MAX);
    assert!(analyse.cycle.is_none());
    db.close().await;
}

#[tokio::test]
async fn une_chaine_trop_longue_est_refusee_a_l_ecriture() {
    let db = base().await;
    let erreur = chaine(&db, PROFONDEUR_MAX + 1).await.unwrap_err().to_string();

    assert!(erreur.contains("trop longue"), "{erreur}");
    // Le message nomme la chaîne entière : sans elle, « profondeur dépassée »
    // est une information qu'il faut aller chercher soi-même.
    assert!(erreur.contains("r0 → r1"), "la chaîne doit être tracée : {erreur}");
    assert!(
        erreur.contains("deux choses au lieu d'une"),
        "le message doit dire ce que ça révèle : {erreur}"
    );
    db.close().await;
}

/// La déclaration refusée **n'est pas écrite** : le refus est à l'écriture, pas
/// un avertissement après coup.
#[tokio::test]
async fn la_declaration_refusee_n_entre_pas() {
    let db = base().await;
    let _ = chaine(&db, PROFONDEUR_MAX + 1).await;

    // La voie fautive — celle qui a fait déborder, tout en haut de la chaîne —
    // n'existe pas.
    let voies = fournisseur::lister(&db).await.unwrap();
    assert!(
        !voies.iter().any(|v| v.cible.as_deref() == Some("r0")),
        "la voie refusée est restée en base : {voies:?}"
    );
    // Et le graphe restant est sain.
    composition::exiger_toutes_bornees(&db).await.unwrap();
    db.close().await;
}

#[tokio::test]
async fn un_cycle_est_refuse_et_la_boucle_est_nommee() {
    let db = base().await;
    declarer(&db, &["a", "b"]).await;
    recette_de(&db, "faire-a", "a", &["b"]).await.unwrap();
    recette_de(&db, "faire-b", "b", &["a"]).await.unwrap();
    voie_recette(&db, "a", "faire-a").await.unwrap();

    // Cette voie-ci ferme la boucle : faire-b a besoin de a, produit par
    // faire-a, qui a besoin de b, que faire-b produirait.
    let erreur = voie_recette(&db, "b", "faire-b").await.unwrap_err().to_string();
    assert!(erreur.contains("cycle"), "{erreur}");
    assert!(erreur.contains("faire-a"), "la boucle doit être nommée : {erreur}");
    assert!(
        erreur.contains("rien ne peut commencer"),
        "le message doit dire pourquoi : {erreur}"
    );

    // La voie fautive a été défaite : le graphe reste sain.
    composition::exiger_toutes_bornees(&db).await.unwrap();
    db.close().await;
}

/// Une recette qui se réclamerait elle-même : le cas le plus court, et le plus
/// facile à écrire par distraction.
#[tokio::test]
async fn une_recette_qui_depend_de_son_propre_produit_est_refusee() {
    let db = base().await;
    declarer(&db, &["a", "b"]).await;
    recette_de(&db, "boucler", "a", &["b"]).await.unwrap();
    voie_recette(&db, "b", "boucler").await.unwrap_err();
    db.close().await;
}

// ── Ce que le parcours rapporte ─────────────────────────────────────────────

#[tokio::test]
async fn une_recette_sans_composition_est_a_profondeur_zero() {
    let db = base().await;
    declarer(&db, &["a", "b"]).await;
    recette_de(&db, "simple", "a", &["b"]).await.unwrap();

    let analyse = composition::analyser(&db, "simple").await.unwrap();
    assert_eq!(analyse.profondeur, 0);
    assert_eq!(analyse.plus_long, vec!["simple"]);
    db.close().await;
}

/// La garde regarde **tout le graphe**, pas seulement la déclaration en cours :
/// déclarer une voie au milieu peut allonger une chaîne à laquelle on ne pensait
/// pas.
#[tokio::test]
async fn le_socle_embarque_reste_borne() {
    let db = base().await;
    solo_core::socle::amorcer(&db).await.unwrap();
    composition::exiger_toutes_bornees(&db).await.unwrap();

    let analyse = composition::analyser(&db, "preparer-lancement").await.unwrap();
    assert!(analyse.profondeur <= PROFONDEUR_MAX);
    assert!(analyse.cycle.is_none());
    db.close().await;
}

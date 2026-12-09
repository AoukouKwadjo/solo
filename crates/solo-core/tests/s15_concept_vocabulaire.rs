//! Test de session **S15** — phase D, tâche d'idéation `archi-concept-vocabulaire`.
//!
//! « Exiger qu'un ingrédient référence un concept déclaré et refuser tout code
//! inconnu. Créer un concept devient un acte délibéré et visible au lieu d'un
//! effet de bord de la frappe — c'est la seule parade déterministe à la
//! duplication de sens, celle qui tue la réutilisation. »
//!
//! Première tâche du thème **Décision**, et la première que son workflow
//! réclame : *« ingrédients en vocabulaire contrôlé, **avant toute recette** »*.
//!
//! Trois choses sont vérifiées ici, dans cet ordre d'importance :
//!
//! 1. **le refus** — un code inconnu n'entre pas, et le message dit quoi faire ;
//! 2. **l'acte délibéré** — il n'existe aucun chemin de création implicite,
//!    contrairement à `type_connaissance`, qui naît de l'entrée d'un élément ;
//! 3. **le refus à l'écriture** — l'import d'un tableur qui vise un concept
//!    inconnu échoue **avant** que la moindre ligne entre.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service::{self as projets, Colonne, Mapping};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s15_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Concepts".into(),
            chemin: format!("/tmp/s15-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

fn concept(code: &str) -> NouveauConcept {
    NouveauConcept {
        code: code.into(),
        libelle: Some(code.to_uppercase()),
        description: None,
        ordre: 0,
    }
}

// ── 1. Le refus ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn un_code_inconnu_est_refuse_et_le_message_dit_quoi_faire() {
    let db = base().await;
    concept::declarer(&db, &concept("titre")).await.unwrap();

    let erreur = concept::exiger(&db, &["titre", "budget"])
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("budget"), "l'inconnu doit être nommé : {erreur}");
    // Le connu n'est pas accusé — il apparaît en fin de message, mais comme
    // **suggestion** : savoir ce qui existe déjà est la moitié de l'aide.
    let (accuses, suggestions) = erreur.split_once("vise un concept existant").unwrap();
    assert!(!accuses.contains("titre"), "le connu est accusé : {accuses}");
    assert!(suggestions.contains("titre"), "les concepts existants doivent être proposés");
    assert!(
        erreur.contains("déclare-le d'abord"),
        "le message doit dire quoi faire : {erreur}"
    );
    db.close().await;
}

/// Refuser au premier inconnu obligerait à recommencer douze fois pour un import
/// de douze colonnes. On les nomme tous, en une phrase.
#[tokio::test]
async fn tous_les_inconnus_sont_nommes_d_un_coup() {
    let db = base().await;
    let erreur = concept::exiger(&db, &["alpha", "beta", "gamma"])
        .await
        .unwrap_err()
        .to_string();
    for manquant in ["alpha", "beta", "gamma"] {
        assert!(erreur.contains(manquant), "{manquant} absent de : {erreur}");
    }
    db.close().await;
}

#[tokio::test]
async fn un_vocabulaire_complet_passe_sans_bruit() {
    let db = base().await;
    for code in ["titre", "statut", "cout.machine"] {
        concept::declarer(&db, &concept(code)).await.unwrap();
    }
    assert!(concept::exiger(&db, &["titre", "statut"]).await.is_ok());
    // Une exigence vide n'est pas une erreur : tout n'a pas d'ingrédient.
    assert!(concept::exiger(&db, &[]).await.is_ok());
    db.close().await;
}

// ── 2. L'acte délibéré ──────────────────────────────────────────────────────

#[tokio::test]
async fn la_forme_du_code_est_imposee() {
    let db = base().await;
    // Sans forme imposée, « Titre », « titre_2 » et « titre » seraient trois
    // concepts — la duplication qu'on cherche à empêcher, dans sa forme la plus
    // bête.
    for mauvais in ["Titre", "type_projet", "titre.", "-titre", "a--b", ""] {
        assert!(
            concept::declarer(&db, &concept(mauvais)).await.is_err(),
            "« {mauvais} » aurait dû être refusé"
        );
    }
    assert!(concept::lister(&db).await.unwrap().is_empty());

    // Les espaces autour, eux, sont **rognés** plutôt que refusés : ils ne
    // créent aucune ambiguïté une fois enlevés, et un refus ici n'apprendrait
    // rien à personne.
    concept::declarer(&db, &concept("  titre  ")).await.unwrap();
    assert_eq!(concept::lister(&db).await.unwrap()[0].code, "titre");
    db.close().await;
}

/// La parade contre la frappe, pas contre le sens : `type-projet` et
/// `typeprojet` se réduisent au même, et le second est refusé **en nommant le
/// premier**. Deux mots réellement différents, eux, passent.
#[tokio::test]
async fn un_quasi_doublon_de_frappe_est_refuse_en_nommant_l_existant() {
    let db = base().await;
    concept::declarer(&db, &concept("type-projet")).await.unwrap();

    let erreur = concept::declarer(&db, &concept("typeprojet"))
        .await
        .unwrap_err()
        .to_string();
    assert!(
        erreur.contains("type-projet"),
        "le refus doit nommer l'existant : {erreur}"
    );

    // Le sens n'est pas jugé : « acheteur » et « client » coexistent, et c'est
    // volontaire — les distinguer demanderait de comprendre.
    concept::declarer(&db, &concept("client")).await.unwrap();
    concept::declarer(&db, &concept("acheteur")).await.unwrap();
    assert_eq!(concept::lister(&db).await.unwrap().len(), 3);
    db.close().await;
}

#[tokio::test]
async fn redeclarer_precise_au_lieu_de_dupliquer() {
    let db = base().await;
    concept::declarer(&db, &concept("statut")).await.unwrap();
    concept::declarer(
        &db,
        &NouveauConcept {
            code: "statut".into(),
            libelle: Some("État d'avancement".into()),
            description: Some("où en est une tâche".into()),
            ordre: 10,
        },
    )
    .await
    .unwrap();

    let liste = concept::lister(&db).await.unwrap();
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].libelle.as_deref(), Some("État d'avancement"));
    db.close().await;
}

#[tokio::test]
async fn retirer_desactive_sans_supprimer() {
    let db = base().await;
    concept::declarer(&db, &concept("obsolete")).await.unwrap();
    concept::retirer(&db, "obsolete").await.unwrap();

    assert!(!concept::existe(&db, "obsolete").await.unwrap());
    assert!(concept::exiger(&db, &["obsolete"]).await.is_err());
    // La ligne existe toujours : des déclarations peuvent s'y référer.
    let restantes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM registre_entree WHERE registre = 'concept' AND code = 'obsolete'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(restantes, 1);
    db.close().await;
}

/// Le contraste qui donne son sens à toute la tâche : les **types** naissent de
/// l'entrée d'un élément, sans permission ; les **concepts**, jamais.
#[tokio::test]
async fn un_type_se_cree_tout_seul_un_concept_jamais() {
    let db = base().await;
    let p = projet(&db).await;

    projets::saisir(
        &db,
        p,
        &projets::Saisie {
            texte: "une note".into(),
            type_code: Some("type-jamais-vu".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    // Le type est né tout seul : une source doit pouvoir entrer sans permission.
    let types: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM type_connaissance WHERE code = 'type-jamais-vu'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(types, 1);

    // Le concept homonyme, lui, n'existe pas — et n'existera que déclaré.
    assert!(!concept::existe(&db, "type-jamais-vu").await.unwrap());
    db.close().await;
}

// ── 3. Le refus à l'écriture, sur un vrai consommateur ──────────────────────

fn mapping(concepts_requis: bool) -> Mapping {
    Mapping {
        type_code: "tache".into(),
        separateur: Some(";".into()),
        colonne_cle: Some("id".into()),
        colonne_corps: None,
        concepts_requis,
        colonnes: vec![
            Colonne {
                colonne: "titre".into(),
                vers: "titre".into(),
            },
            Colonne {
                colonne: "etat".into(),
                vers: "statut".into(),
            },
        ],
    }
}

const FEUILLE: &str = "id;titre;etat\nt1;Première;ouvert\n";

#[tokio::test]
async fn un_import_exigeant_refuse_avant_que_rien_n_entre() {
    let db = base().await;
    let p = projet(&db).await;
    concept::declarer(&db, &concept("titre")).await.unwrap();
    // « statut » n'est pas déclaré.

    let erreur = projets::importer_tableur(&db, p, FEUILLE, &mapping(true))
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("statut"), "{erreur}");

    // Rien n'est entré : le refus est **à l'écriture**, pas une surprise
    // d'exécution qu'il faudrait ensuite corriger ligne par ligne.
    assert!(projets::lister_connaissance(&db, p).await.unwrap().is_empty());
    let ingestions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ingestion WHERE projet_id = ?")
        .bind(p)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(ingestions, 0);

    // Déclarer le concept manquant débloque le même import, tel quel.
    concept::declarer(&db, &concept("statut")).await.unwrap();
    let import = projets::importer_tableur(&db, p, FEUILLE, &mapping(true))
        .await
        .unwrap();
    assert_eq!(import.elements, 1);
    db.close().await;
}

/// Le Socle ne dépend pas du Catalogue : sans exigence, l'import passe avec des
/// codes libres. C'est ce que l'idéation prescrit explicitement — en faire un
/// prérequis dur ferait dépendre le Socle du thème Décision.
#[tokio::test]
async fn sans_exigence_le_socle_reste_independant() {
    let db = base().await;
    let p = projet(&db).await;

    let import = projets::importer_tableur(&db, p, FEUILLE, &mapping(false))
        .await
        .unwrap();
    assert_eq!(import.elements, 1);
    assert!(concept::lister(&db).await.unwrap().is_empty());
    db.close().await;
}

/// Rien n'est semé : le vocabulaire d'ingrédients décrit les **projets**, pas
/// Solo. Le semer dans une migration reviendrait à décider à leur place — c'est
/// l'objet d'une autre tâche (`archi-portee-cascade`).
#[tokio::test]
async fn le_vocabulaire_part_vide() {
    let db = base().await;
    assert!(concept::lister(&db).await.unwrap().is_empty());
    // …alors que les registres qui décrivent Solo, eux, sont semés.
    assert!(!solo_core::registre::codes(&db, solo_core::registre::MODULE)
        .await
        .unwrap()
        .is_empty());
    db.close().await;
}

//! Test de session **S73** — idéation `intrafassage`, tâche
//! `intra-pattern-organisation`.
//!
//! « Un motif détecté ne modifie **rien**. Il autorise une proposition, et
//! c'est tout son rôle. »
//!
//! Le moment décisif : **un motif détecté n'a rien déplacé**.

use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::contexte_local::{self as ctxl, NouvellePage};
use solo_core::db::{self, Db};
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::motif::{self, Genre, Portee, MODULE_EN_TETE_RAPPORT, REPLIE_PART};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::usage::{self, Issue, OBSERVATIONS_MIN};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Un groupe `web` organisé `atelier` puis `depot`, et un projet dedans.
async fn monde() -> (Db, i64) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s73_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let db = db::connect(&dossier.join("solo.db")).await.unwrap();
    groupe::declarer(
        &db,
        &NouveauGroupe {
            code: "web".into(),
            nom: "Web".into(),
            ressemblance: "des sites".into(),
            ordre: 0,
        },
    )
    .await
    .unwrap();
    for (i, code) in ["atelier", "depot"].iter().enumerate() {
        ctxg::admettre(
            &db,
            &NouveauModule {
                code: (*code).into(),
                titre: (*code).into(),
                icone: String::new(),
                probleme: "un problème".into(),
            },
        )
        .await
        .unwrap();
        ctxg::organiser(&db, "web", code, i as i64, "").await.unwrap();
        for page in ["a", "b"] {
            ctxl::declarer_page(
                &db,
                &NouvellePage {
                    module_code: (*code).into(),
                    code: page.into(),
                    titre: page.into(),
                    ordre: 0,
                    projet_id: None,
                },
            )
            .await
            .unwrap();
        }
    }
    let p = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Motif".into(),
            chemin: format!("/tmp/s73p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    groupe::rattacher(&db, "web", p).await.unwrap();
    (db, p)
}

async fn ouvrir(db: &Db, niveau: &str, cible: &str, p: i64, fois: i64) {
    for _ in 0..fois {
        usage::noter(db, niveau, cible, Some(p), Issue::Ouvert).await.unwrap();
    }
}

/// **Le moment décisif** : un motif détecté n'a rien déplacé.
#[tokio::test]
async fn un_motif_detecte_n_a_rien_deplace() {
    let (db, p) = monde().await;
    // `depot` est en second, et on l'ouvre dix fois plus que `atelier`.
    ouvrir(&db, usage::MODULE, "atelier", p, 1).await;
    ouvrir(&db, usage::MODULE, "depot", p, OBSERVATIONS_MIN * 2).await;

    let motifs = motif::du_projet(&db, p).await.unwrap();
    let en_tete = motifs.iter().find(|m| m.genre == Genre::ModuleEnTete).unwrap();
    assert_eq!(en_tete.cible, "depot");
    assert!(en_tete.autorise.contains("en tête"));

    // Et l'organisation **n'a pas bougé**.
    let organisation = ctxg::organisation(&db, "web").await.unwrap();
    assert_eq!(
        organisation[0].code, "atelier",
        "constater n'est pas décider : le motif autorise, il ne fait pas"
    );
}

/// Une page jamais consultée — alors que son module l'est — est un motif.
///
/// Elle n'a **aucun compteur** : c'est justement ce qui la définit, et c'est
/// pour ça qu'elle doit être fabriquée à zéro depuis les déclarations.
#[tokio::test]
async fn une_page_jamais_consultee_est_un_motif() {
    let (db, p) = monde().await;
    ouvrir(&db, usage::MODULE, "atelier", p, OBSERVATIONS_MIN).await;
    ouvrir(&db, usage::PAGE, "atelier/a", p, OBSERVATIONS_MIN).await;
    // `atelier/b` : jamais.

    let motifs = motif::du_projet(&db, p).await.unwrap();
    let jamais: Vec<&str> = motifs
        .iter()
        .filter(|m| m.genre == Genre::PageJamaisConsultee)
        .map(|m| m.cible.as_str())
        .collect();
    assert_eq!(jamais, ["atelier/b"]);
    // Les pages de `depot` ne sont pas un motif : `depot` n'a jamais été ouvert.
}

/// Un composant abandonné presque toujours est un motif.
#[tokio::test]
async fn un_composant_toujours_replie_est_un_motif() {
    let (db, p) = monde().await;
    for _ in 0..10 {
        usage::noter(&db, usage::COMPOSANT, "branches", Some(p), Issue::Ouvert)
            .await
            .unwrap();
        usage::noter(&db, usage::COMPOSANT, "branches", Some(p), Issue::Abandonne)
            .await
            .unwrap();
    }
    let motifs = motif::du_projet(&db, p).await.unwrap();
    let replie = motifs
        .iter()
        .find(|m| m.genre == Genre::ComposantToujoursReplie)
        .unwrap();
    assert_eq!(replie.cible, "branches");
    assert!(replie.constat.contains("100 %"));
}

/// **Sous le seuil, pas de motif** : un coup de chance n'autorise rien.
#[tokio::test]
async fn sous_le_seuil_aucun_motif() {
    let (db, p) = monde().await;
    ouvrir(&db, usage::MODULE, "depot", p, OBSERVATIONS_MIN - 1).await;
    assert!(motif::du_projet(&db, p).await.unwrap().is_empty());
}

/// La portée suit les compteurs : ceux du projet donnent des motifs de projet,
/// les globaux des motifs de groupe.
#[tokio::test]
async fn la_portee_suit_les_compteurs() {
    let (db, p) = monde().await;
    ouvrir(&db, usage::MODULE, "depot", p, OBSERVATIONS_MIN * 2).await;

    let du_projet = motif::du_projet(&db, p).await.unwrap();
    assert!(du_projet.iter().all(|m| m.portee == Portee::Projet));

    let du_groupe = motif::du_groupe(&db, "web").await.unwrap();
    assert!(du_groupe.iter().all(|m| m.portee == Portee::Groupe));
    assert!(!du_groupe.is_empty(), "la globale est la somme des projets");
}

/// **Test structurel** — le module n'écrit rien, et ses seuils sont déclarés.
#[test]
fn constater_n_est_pas_decider() {
    let source = include_str!("../src/motif.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for ecriture in ["INSERT", "UPDATE", "DELETE", "organiser(", "poser_composant(", "retirer_page(", "::retirer("] {
        assert!(
            !code.contains(ecriture),
            "`{ecriture}` dans motif.rs : un motif constate, il ne déplace pas les meubles"
        );
    }
    assert!(code.contains(&format!("pub const MODULE_EN_TETE_RAPPORT: f64 = {MODULE_EN_TETE_RAPPORT:.1};")));
    assert!(code.contains(&format!("pub const REPLIE_PART: f64 = {REPLIE_PART:.1};")));
    for derive in ["moyenne", "AVG(", "percentile", "mediane"] {
        assert!(!code.contains(derive), "un seuil dérivé de l'échantillon finit par se croire lui-même");
    }
}

/// **Détection pure** : la même fonction, sans base, sur une table de valeurs.
#[test]
fn la_detection_est_pure() {
    use solo_core::contexte_global::ModuleOrganise;
    use solo_core::usage::Usage;
    let module = |code: &str, ordre: i64| ModuleOrganise {
        code: code.into(),
        titre: code.into(),
        icone: String::new(),
        probleme: String::new(),
        ordre,
        decide_le: String::new(),
        motif: String::new(),
    };
    let u = |niveau: &str, cible: &str, ouvert: i64, abandonne: i64| Usage {
        id: 0,
        uid: String::new(),
        niveau: niveau.into(),
        cible: cible.into(),
        projet_id: None,
        ouvert,
        retenu: ouvert - abandonne,
        abandonne,
        premier_le: String::new(),
        dernier_le: String::new(),
    };
    let organisation = [module("a", 0), module("b", 1)];
    let modules = [u("module", "a", 2, 0), u("module", "b", 10, 0)];
    let pages = [u("page", "a/x", 0, 0)];
    let composants = [u("composant", "c", 10, 9)];

    let motifs = motif::detecter(&organisation, &modules, &pages, &composants, Portee::Groupe);
    let genres: Vec<Genre> = motifs.iter().map(|m| m.genre).collect();
    assert!(genres.contains(&Genre::ModuleEnTete));
    assert!(!genres.contains(&Genre::PageJamaisConsultee), "« a » n'a que 2 ouvertures");
    assert!(genres.contains(&Genre::ComposantToujoursReplie));
}

//! Test de session **S57** — idéation `intrafassage`, tâches
//! `intra-contexte-global` et `intra-module-admission`.
//!
//! « Déclarer, pour un groupe de projets, comment organiser les données […]
//! Exiger qu'un module graphique sache répondre à une seule question : **quel
//! problème est plus facile à régler ici qu'ailleurs ?** »
//!
//! Le test central est celui du refus : sans lui, « cent-trente-neuf commandes
//! servies deviennent cent-trente-neuf écrans ».

use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::db::{self, Db};
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s57_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> i64 {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Ctx".into(),
            chemin: format!("/tmp/s57p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn groupe_web(db: &Db) {
    groupe::declarer(
        db,
        &NouveauGroupe {
            code: "web".into(),
            nom: "Sites web".into(),
            ressemblance: "du Laravel avec une base et un dépôt git".into(),
            ordre: 0,
        },
    )
    .await
    .unwrap();
}

fn module(code: &str, probleme: &str) -> NouveauModule {
    NouveauModule {
        code: code.into(),
        titre: code.into(),
        icone: "box".into(),
        probleme: probleme.into(),
    }
}

/// **Le test qui porte la tâche.** Un module qui ne sait pas dire quel problème
/// il règle mieux qu'ailleurs n'entre pas au catalogue.
///
/// C'est le seul rempart contre le catalogue : ajouter un écran est toujours
/// justifiable localement, et 139 commandes sont servies.
#[tokio::test]
async fn un_module_sans_probleme_n_existe_pas() {
    let db = base().await;
    let message = ctxg::admettre(&db, &module("divers", "  "))
        .await
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("plus facile à régler ici qu'ailleurs"),
        "le refus doit poser la question, pas juste échouer : {message}"
    );
    assert!(ctxg::catalogue(&db).await.unwrap().is_empty());

    // Avec une réponse, il entre.
    ctxg::admettre(
        &db,
        &module(
            "git",
            "voir l'état de son dépôt sans ouvrir GitLab ni un client git",
        ),
    )
    .await
    .unwrap();
    assert_eq!(ctxg::catalogue(&db).await.unwrap().len(), 1);
}

/// Le catalogue et l'organisation sont deux choses différentes.
///
/// Admettre un module ne le met dans l'écran de personne : il faut encore
/// l'organiser pour un groupe. C'est ce qui permet à un module d'exister sans
/// être imposé partout.
#[tokio::test]
async fn admettre_n_organise_rien() {
    let db = base().await;
    groupe_web(&db).await;
    ctxg::admettre(&db, &module("git", "l'état du dépôt, sans client git"))
        .await
        .unwrap();

    assert_eq!(ctxg::catalogue(&db).await.unwrap().len(), 1);
    assert!(
        ctxg::organisation(&db, "web").await.unwrap().is_empty(),
        "un module au catalogue ne s'invite pas tout seul dans une organisation"
    );

    ctxg::organiser(&db, "web", "git", 0, "").await.unwrap();
    assert_eq!(ctxg::organisation(&db, "web").await.unwrap().len(), 1);
}

/// Organiser un module absent du catalogue est refusé, et le refus rappelle
/// l'ordre des gestes.
#[tokio::test]
async fn organiser_un_module_inconnu_est_refuse() {
    let db = base().await;
    groupe_web(&db).await;
    let message = ctxg::organiser(&db, "web", "fantome", 0, "")
        .await
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("s'admet avant"),
        "le refus doit dire l'ordre des gestes : {message}"
    );
}

/// L'organisation est **ordonnée**, et c'est son seul réglage.
///
/// C'est aussi le premier que l'observation d'usage contredira : « un module
/// qu'on ouvre systématiquement en premier alors qu'il est en dernier »
/// (`intra-pattern-organisation`).
#[tokio::test]
async fn l_organisation_est_ordonnee() {
    let db = base().await;
    groupe_web(&db).await;
    for (code, ordre) in [("git", 2), ("decision", 0), ("connaissance", 1)] {
        ctxg::admettre(&db, &module(code, "un problème réel")).await.unwrap();
        ctxg::organiser(&db, "web", code, ordre, "").await.unwrap();
    }

    let codes: Vec<String> = ctxg::organisation(&db, "web")
        .await
        .unwrap()
        .into_iter()
        .map(|m| m.code)
        .collect();
    assert_eq!(codes, ["decision", "connaissance", "git"]);

    // Réorganiser, c'est changer l'ordre — pas ajouter une ligne.
    ctxg::organiser(&db, "web", "git", -1, "ouvert en premier neuf fois sur dix")
        .await
        .unwrap();
    let organisation = ctxg::organisation(&db, "web").await.unwrap();
    assert_eq!(organisation.len(), 3, "réorganiser ne duplique pas");
    assert_eq!(organisation[0].code, "git");
    assert_eq!(
        organisation[0].motif, "ouvert en premier neuf fois sur dix",
        "le motif du changement est conservé : une organisation qui bouge doit \
         pouvoir être défaite"
    );
}

/// Un module se retire du catalogue, et disparaît de toutes les organisations.
///
/// La tâche le demande explicitement : « la règle vaut aussi comme critère de
/// **suppression** ». Un catalogue qui ne sait qu'ajouter grossit toujours.
#[tokio::test]
async fn un_module_dont_la_reponse_a_cesse_d_etre_vraie_disparait() {
    let db = base().await;
    groupe_web(&db).await;
    ctxg::admettre(&db, &module("git", "l'état du dépôt")).await.unwrap();
    ctxg::admettre(&db, &module("audit", "auditer une base distante")).await.unwrap();
    ctxg::organiser(&db, "web", "git", 0, "").await.unwrap();
    ctxg::organiser(&db, "web", "audit", 1, "").await.unwrap();
    assert_eq!(ctxg::organisation(&db, "web").await.unwrap().len(), 2);

    ctxg::retirer(&db, "audit").await.unwrap();
    assert_eq!(ctxg::catalogue(&db).await.unwrap().len(), 1);
    assert_eq!(
        ctxg::organisation(&db, "web").await.unwrap().len(),
        1,
        "retirer du catalogue doit retirer des organisations : sinon l'écran \
         garderait un module que plus rien ne décrit"
    );
}

/// Un projet hérite de l'organisation de son groupe — et n'en a aucune sans
/// groupe, ce qui est un état légitime jusqu'au socle.
#[tokio::test]
async fn un_projet_herite_de_l_organisation_de_son_groupe() {
    let db = base().await;
    groupe_web(&db).await;
    ctxg::admettre(&db, &module("git", "l'état du dépôt")).await.unwrap();
    ctxg::organiser(&db, "web", "git", 0, "").await.unwrap();

    let p = projet(&db).await;
    assert!(
        ctxg::du_projet(&db, p).await.unwrap().is_empty(),
        "sans groupe, aucune organisation — et aucune erreur"
    );

    groupe::rattacher(&db, "web", p).await.unwrap();
    let modules = ctxg::du_projet(&db, p).await.unwrap();
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].code, "git");
}

/// Deux groupes s'organisent différemment sans se gêner.
///
/// C'est la raison d'être du groupe : le même module au catalogue peut être
/// central pour les uns et absent chez les autres.
#[tokio::test]
async fn deux_groupes_s_organisent_differemment() {
    let db = base().await;
    groupe_web(&db).await;
    groupe::declarer(
        &db,
        &NouveauGroupe {
            code: "outil".into(),
            nom: "Outils".into(),
            ressemblance: "des CLI sans base ni interface".into(),
            ordre: 1,
        },
    )
    .await
    .unwrap();

    ctxg::admettre(&db, &module("git", "l'état du dépôt")).await.unwrap();
    ctxg::admettre(&db, &module("db", "auditer le schéma")).await.unwrap();

    ctxg::organiser(&db, "web", "git", 0, "").await.unwrap();
    ctxg::organiser(&db, "web", "db", 1, "").await.unwrap();
    ctxg::organiser(&db, "outil", "git", 0, "").await.unwrap();

    assert_eq!(ctxg::organisation(&db, "web").await.unwrap().len(), 2);
    assert_eq!(
        ctxg::organisation(&db, "outil").await.unwrap().len(),
        1,
        "un outil sans base n'a rien à faire d'un module de schéma"
    );
}

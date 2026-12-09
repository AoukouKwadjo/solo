//! Test de session **S71** — idéation `intrafassage`, tâche `intra-module-invite`.
//!
//! « Permettre à un module d'intervenir dans le territoire d'un autre lorsque
//! l'orchestrateur constate un événement qui l'exige. […] Le mécanisme existe
//! déjà : l'orchestrateur lit le journal, écarte ce qui est dérivé et dépose une
//! réaction sans rien exécuter. Il s'agit d'ouvrir la même porte vers la
//! présentation, avec les deux mêmes gardes. »
//!
//! Critère de sortie du thème Squelette : **un signal important est vu même hors
//! de son module**.

use solo_core::concept::{self, NouveauConcept};
use solo_core::contexte_global::{self as ctxg, NouveauModule};
use solo_core::contexte_local::{self as ctxl, NouvellePage};
use solo_core::db::{self, Db};
use solo_core::densite::Cran;
use solo_core::groupe::{self, NouveauGroupe};
use solo_core::invite::{self, NouvelleRegle};
use solo_core::magasin::{ElementCanonique, Magasin, MagasinSqlite};
use solo_core::orchestrateur;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::squelette;
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct Terrain {
    db: Db,
    projet_id: i64,
    projet_uid: String,
}

/// Un monde à deux modules : `depot` (l'hôte) et `sante` (l'invité), et un
/// concept `deploiement` dont l'ignorance doit faire venir la santé chez le dépôt.
async fn terrain() -> Terrain {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s71_db_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let db = db::connect(&dossier.join("solo.db")).await.unwrap();

    registre::definir(
        &db,
        &NouvelleEntree {
            registre: sujet::REGISTRE_GENRE.into(),
            code: "bloc".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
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
    for (code, probleme) in [
        ("depot", "voir l'état du dépôt"),
        ("sante", "voir ce qui manque au projet"),
    ] {
        ctxg::admettre(
            &db,
            &NouveauModule {
                code: code.into(),
                titre: code.into(),
                icone: String::new(),
                probleme: probleme.into(),
            },
        )
        .await
        .unwrap();
        ctxg::organiser(&db, "web", code, 0, "").await.unwrap();
    }
    for (module, page) in [("depot", "etat"), ("sante", "manques")] {
        ctxl::declarer_page(
            &db,
            &NouvellePage {
                module_code: module.into(),
                code: page.into(),
                titre: page.into(),
                ordre: 0,
                projet_id: None,
            },
        )
        .await
        .unwrap();
    }
    for code in ["branches", "deploiement-manquant"] {
        sujet::declarer(
            &db,
            &NouveauSujet {
                genre: "bloc".into(),
                code: code.into(),
                libelle: code.into(),
                description: String::new(),
            },
        )
        .await
        .unwrap();
        vue::declarer(
            &db,
            &NouvelleVue {
                sujet_code: code.into(),
                genre: "tableau".into(),
                cible: format!("t-{code}"),
                cout_rendu: 0,
                cout_attention: 1,
                projet_id: None,
                capacite_requise: None,
                moment_opportun: None,
                condition_opportune: None,
                sujet_opportun: None,
                synthese: false,
                cible_brut: None,
                cran: None,
            },
        )
        .await
        .unwrap();
    }
    ctxl::poser_composant(&db, "depot", "etat", "branches", 0, None).await.unwrap();
    ctxl::poser_composant(&db, "sante", "manques", "deploiement-manquant", 0, None)
        .await
        .unwrap();

    concept::declarer(
        &db,
        &NouveauConcept {
            code: "deploiement".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();

    let projet = projets::creer_projet(
        &db,
        &NouveauProjet {
            nom: "Invite".into(),
            chemin: format!("/tmp/s71p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap();
    groupe::rattacher(&db, "web", projet.id).await.unwrap();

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

fn regle() -> NouvelleRegle {
    NouvelleRegle {
        code: "sante-chez-depot".into(),
        libelle: "Déploiement à renseigner".into(),
        condition: "concept-inconnu".into(),
        sujet_condition: "deploiement".into(),
        sujet_code: "deploiement-manquant".into(),
        module_hote: "depot".into(),
        page_hote: "etat".into(),
    }
}

/// **Le critère de sortie du thème** : un signal important est vu hors de son
/// module.
///
/// La santé du projet (concept `deploiement` inconnu) s'invite dans la page
/// d'état du dépôt — le module qu'on a ouvert, pas celui qu'on a ignoré.
#[tokio::test]
async fn un_signal_important_est_vu_hors_de_son_module() {
    let t = terrain().await;
    invite::declarer(&t.db, &regle()).await.unwrap();
    let m = MagasinSqlite::nouveau(&t.db);

    // Avant tout événement : aucun invité.
    let avant = squelette::assembler(&t.db, t.projet_id, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    let page_depot = |s: &solo_core::squelette::Squelette| {
        s.modules
            .iter()
            .find(|m| m.code == "depot")
            .unwrap()
            .pages[0]
            .clone()
    };
    assert!(page_depot(&avant).invites.is_empty());

    // Un événement réveille l'orchestrateur, qui **dépose**.
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();
    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    assert_eq!(passage.invitees.len(), 1, "une invitation a été déposée");
    assert_eq!(passage.invitees[0].regle, "sante-chez-depot");

    // Et l'invité apparaît chez l'hôte — en appel à l'action, pas en plein.
    let apres = squelette::assembler(&t.db, t.projet_id, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    let page = page_depot(&apres);
    assert_eq!(page.invites.len(), 1);
    assert_eq!(page.invites[0].sujet_code, "deploiement-manquant");
    assert_eq!(
        page.invites[0].cran,
        Cran::AppelAAction,
        "un invité dit qu'il y a quelque chose à voir ailleurs, il ne s'installe pas"
    );
    assert!(
        page.invites[0].parce_que.contains("deploiement"),
        "et il dit pourquoi il est là : {}",
        page.invites[0].parce_que
    );
    // Le résident, lui, n'a pas bougé.
    assert_eq!(page.composants[0].sujet_code, "branches");
    t.db.close().await;
}

/// **Première garde** : une écriture d'origine dérivée n'invite personne.
///
/// Sans elle, un module invité par une recette réinviterait à chaque déroulement
/// — l'outil tournerait en rond tout seul (S46).
#[tokio::test]
async fn une_ecriture_derivee_n_invite_personne() {
    let t = terrain().await;
    invite::declarer(&t.db, &regle()).await.unwrap();
    let m = MagasinSqlite::nouveau(&t.db);

    // Une écriture de **recette** dans la mémoire : l'origine dérivée de S46.
    // Le concept `deploiement` reste inconnu — la condition serait vraie — mais
    // l'origine écarte l'événement avant même qu'on évalue quoi que ce soit.
    concept::declarer(
        &t.db,
        &NouveauConcept {
            code: "arbre".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    solo_core::memoire::noter(&t.db, t.projet_id, "arbre", "x", "recette")
        .await
        .unwrap();

    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    assert!(passage.ignores_derives >= 1);
    assert!(
        passage.invitees.is_empty(),
        "une origine dérivée ne réveille pas plus la présentation que la décision"
    );
    t.db.close().await;
}

/// **Seconde garde** : toute invitation garde le rang et le sujet qui l'ont
/// provoquée. Une intervention sans trace est une intervention qu'on ne peut
/// pas expliquer.
#[tokio::test]
async fn toute_invitation_garde_sa_trace() {
    let t = terrain().await;
    invite::declarer(&t.db, &regle()).await.unwrap();
    let m = MagasinSqlite::nouveau(&t.db);
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();

    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    let inv = &passage.invitees[0];
    assert!(inv.rang > 0, "le rang du journal qui a réveillé");
    assert_eq!(inv.sujet, "uid-a", "et le sujet de l'événement");
    t.db.close().await;
}

/// Le même rang relu ne dépose pas deux fois (le curseur n'avance que sur
/// accusé, S45) — et deux événements distincts ne font qu'**un** invité visible :
/// un signal répété n'informe pas davantage.
#[tokio::test]
async fn un_signal_repete_n_informe_pas_davantage() {
    let t = terrain().await;
    invite::declarer(&t.db, &regle()).await.unwrap();
    let m = MagasinSqlite::nouveau(&t.db);

    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();
    orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    m.porter(&[element("uid-b", &t.projet_uid)]).await.unwrap();
    orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();

    assert_eq!(
        invite::en_attente(&t.db, t.projet_id).await.unwrap().len(),
        2,
        "deux dépôts, deux traces"
    );
    let s = squelette::assembler(&t.db, t.projet_id, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    let page = &s.modules.iter().find(|m| m.code == "depot").unwrap().pages[0];
    assert_eq!(page.invites.len(), 1, "mais un seul invité visible par règle");
    t.db.close().await;
}

/// Une fois la condition levée, plus aucune nouvelle invitation — et une
/// invitation close disparaît de la page sans disparaître de la trace.
#[tokio::test]
async fn une_invitation_close_quitte_la_page_mais_pas_la_trace() {
    let t = terrain().await;
    invite::declarer(&t.db, &regle()).await.unwrap();
    let m = MagasinSqlite::nouveau(&t.db);
    m.porter(&[element("uid-a", &t.projet_uid)]).await.unwrap();
    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    let id = passage.invitees[0].id;

    invite::clore(&t.db, id, invite::VUE).await.unwrap();

    let s = squelette::assembler(&t.db, t.projet_id, Moment::CoupDOeil, &[])
        .await
        .unwrap();
    let page = &s.modules.iter().find(|m| m.code == "depot").unwrap().pages[0];
    assert!(page.invites.is_empty());

    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM invitation WHERE id = ?")
        .bind(id)
        .fetch_one(&t.db)
        .await
        .unwrap();
    assert_eq!(n, 1, "close, pas supprimée : la trace reste");

    // La condition levée : plus rien à déposer.
    solo_core::memoire::noter(&t.db, t.projet_id, "deploiement", "vercel", "test")
        .await
        .unwrap();
    m.porter(&[element("uid-b", &t.projet_uid)]).await.unwrap();
    let passage = orchestrateur::reagir(&t.db, &m, t.projet_id).await.unwrap();
    assert!(passage.invitees.is_empty());
    t.db.close().await;
}

/// Trois refus à la déclaration d'une règle.
#[tokio::test]
async fn une_regle_fautive_est_refusee() {
    let t = terrain().await;
    let mut r = regle();
    r.condition = "il-pleut".into();
    assert!(invite::declarer(&t.db, &r).await.unwrap_err().to_string().contains("condition inconnue"));

    let mut r = regle();
    r.sujet_code = "fantome".into();
    assert!(invite::declarer(&t.db, &r).await.unwrap_err().to_string().contains("sujet inconnu"));

    let mut r = regle();
    r.module_hote = "nulle-part".into();
    assert!(invite::declarer(&t.db, &r).await.unwrap_err().to_string().contains("absent du catalogue"));
    t.db.close().await;
}

/// **Test structurel** — aucune seconde porte, aucun second évaluateur.
///
/// `invite.rs` ne lit pas le journal et n'évalue pas de condition lui-même : il
/// est appelé par l'orchestrateur et réutilise `declencheur::satisfaite`. Un
/// second lecteur de journal aurait son propre curseur, et deux curseurs
/// divergent.
#[test]
fn la_meme_porte_et_pas_une_seconde() {
    let source = include_str!("../src/invite.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for interdit in ["journal::", "s_abonner", "nouveautes(", "accuser("] {
        assert!(
            !code.contains(interdit),
            "`{interdit}` dans invite.rs : ce serait une seconde porte sur le journal"
        );
    }
    assert!(code.contains("declencheur::satisfaite"));

    let orch = include_str!("../src/orchestrateur.rs");
    assert!(
        orch.contains("invite::deposer_satisfaites"),
        "l'orchestrateur doit ouvrir lui-même la porte vers la présentation"
    );
}

//! Test de session **S23** — phase D, tâche d'idéation `archi-portee-cascade`.
//!
//! « Embarquer le socle déclaratif dans le binaire et l'ingérer au premier
//! démarrage, comme les gabarits actuels. Un projet le **surcharge** depuis son
//! propre `.solo/` **sans le remplacer**, et ne peut en aucun cas y ajouter un
//! verbe. »
//!
//! Trois affirmations, trois familles de tests :
//!
//! 1. **l'outil sert à quelque chose à la première ouverture** — l'amorçage
//!    remplit le vocabulaire, les recettes et les voies ;
//! 2. **surcharger n'est pas remplacer** — la voie d'un projet prime *pour lui*,
//!    et le socle continue de valoir pour les autres ;
//! 3. **aucun fichier ne peut ajouter un verbe** — ni le socle, ni un projet.

use solo_core::db::{self, Db};
use solo_core::fournisseur::{self, Moment};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::{concept, recette, socle};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s23_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

/// Un projet dont le `.solo/` est un dossier temporaire, prêt à recevoir un
/// `decision.json`.
async fn projet(db: &Db, nom: &str) -> (i64, std::path::PathBuf) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let racine = std::env::temp_dir().join(format!("solo_s23_{nom}_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(racine.join(".solo")).unwrap();
    let id = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: nom.into(),
            chemin: racine.to_string_lossy().to_string(),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id;
    (id, racine)
}

// ── 1. L'outil sert à quelque chose dès la première ouverture ───────────────

#[tokio::test]
async fn l_amorcage_remplit_le_vocabulaire_les_recettes_et_les_voies() {
    let db = base().await;
    // Avant : tout est vide, et l'écran Décision serait correct… et blanc.
    assert!(concept::lister(&db).await.unwrap().is_empty());
    assert!(recette::lister(&db).await.unwrap().is_empty());

    let applique = socle::amorcer(&db).await.unwrap();
    assert!(applique.concepts >= 10);
    assert!(applique.recettes >= 2);
    assert!(applique.fournisseurs >= 8);

    assert!(concept::existe(&db, "commande-lancement").await.unwrap());
    let r = recette::obtenir(&db, "preparer-lancement").await.unwrap().unwrap();
    assert_eq!(r.recette.produit, "script-lancement");
    // Les étapes citent des verbes du registre fermé — vérifié à l'écriture.
    assert!(!r.etapes.is_empty());
    db.close().await;
}

/// Idempotent : on l'applique à chaque démarrage sans se demander si c'est le
/// premier. Sans cette propriété, il faudrait une trace « déjà amorcé » — donc
/// un état de plus à maintenir juste.
#[tokio::test]
async fn amorcer_dix_fois_ne_duplique_rien() {
    let db = base().await;
    for _ in 0..10 {
        socle::amorcer(&db).await.unwrap();
    }
    let concepts = concept::lister(&db).await.unwrap().len();
    let recettes = recette::lister(&db).await.unwrap().len();
    let voies = fournisseur::lister(&db).await.unwrap().len();

    socle::amorcer(&db).await.unwrap();
    assert_eq!(concept::lister(&db).await.unwrap().len(), concepts);
    assert_eq!(recette::lister(&db).await.unwrap().len(), recettes);
    assert_eq!(fournisseur::lister(&db).await.unwrap().len(), voies);
    db.close().await;
}

/// Le seul test qui dise vraiment « l'outil est utilisable » : sur un projet
/// neuf, une recette du socle a des manques **et une voie pour chacun**.
#[tokio::test]
async fn un_projet_neuf_a_deja_un_plan_utilisable() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (p, _r) = projet(&db, "neuf").await;

    let plan = fournisseur::plan(&db, p, "preparer-lancement", Moment::Repos)
        .await
        .unwrap();
    assert!(!plan.prete, "rien n'est connu d'un projet neuf");
    assert!(!plan.pistes.is_empty());
    // Chaque manque a au moins une voie : aucune impasse dès le départ.
    assert!(
        plan.impasses.is_empty(),
        "le socle doit couvrir ses propres ingrédients, eu {:?}",
        plan.impasses
    );
    db.close().await;
}

// ── 2. Surcharger n'est pas remplacer ───────────────────────────────────────

/// **Surcharger, c'est masquer la voie de même (genre, cible)** — à ne pas
/// confondre avec « passer devant », qui est une affaire de coût et de moment
/// (S17/S19). Ici le projet redéclare la question du socle : une seule subsiste,
/// la sienne.
#[tokio::test]
async fn la_voie_d_un_projet_masque_celle_du_socle() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (p, racine) = projet(&db, "surcharge").await;
    let du_socle = fournisseur::pour(&db, p, "commande-lancement", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(du_socle.len(), 1);
    assert_eq!(du_socle[0].projet_id, None);

    // Même genre, même cible (aucune) : ce projet formule la question autrement
    // et la juge moins coûteuse.
    std::fs::write(
        racine.join(".solo").join("decision.json"),
        r#"{ "fournisseurs": [
              { "concept": "commande-lancement", "genre": "question",
                "cout_machine": 0, "cout_attention": 1 }
            ] }"#,
    )
    .unwrap();
    let applique = socle::charger_projet(&db, p).await.unwrap().unwrap();
    assert_eq!(applique.fournisseurs, 1);

    let voies = fournisseur::pour(&db, p, "commande-lancement", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(voies.len(), 1, "une seule voie : celle du socle est masquée");
    assert_eq!(voies[0].projet_id, Some(p));
    assert_eq!(voies[0].cout_attention, 1);
    db.close().await;
}

/// « Sans le remplacer » : un autre projet garde la voie du socle. C'est la
/// moitié de la phrase qu'une simple redéclaration globale aurait cassée.
#[tokio::test]
async fn le_socle_reste_valable_pour_les_autres_projets() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (a, racine_a) = projet(&db, "a").await;
    let (b, _racine_b) = projet(&db, "b").await;

    std::fs::write(
        racine_a.join(".solo").join("decision.json"),
        r#"{ "fournisseurs": [
              { "concept": "port-dev", "genre": "question",
                "cible": "Quel port Vite occupe-t-il ?",
                "cout_machine": 0, "cout_attention": 1 }
            ] }"#,
    )
    .unwrap();
    socle::charger_projet(&db, a).await.unwrap();

    let chez_a = fournisseur::pour(&db, a, "port-dev", Moment::Repos).await.unwrap();
    let chez_b = fournisseur::pour(&db, b, "port-dev", Moment::Repos).await.unwrap();
    assert_eq!(chez_a[0].cible.as_deref(), Some("Quel port Vite occupe-t-il ?"));
    assert_eq!(chez_a[0].projet_id, Some(a));
    // Et la voie du projet A n'est pas visible chez B, qui garde celle du socle.
    assert!(chez_b.iter().all(|v| v.projet_id.is_none()));
    assert_ne!(chez_b[0].cible, chez_a[0].cible);
    db.close().await;
}

/// Une surcharge remplace la voie **de même (genre, cible)**, pas les autres :
/// un projet peut ajouter une voie sans faire disparaître celle du socle.
#[tokio::test]
async fn une_voie_ajoutee_coexiste_avec_celle_du_socle() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (p, racine) = projet(&db, "ajout").await;

    std::fs::write(
        racine.join(".solo").join("decision.json"),
        r#"{ "fournisseurs": [
              { "concept": "commande-test", "genre": "calcul", "cible": "package.json",
                "cout_machine": 1, "cout_attention": 0 }
            ] }"#,
    )
    .unwrap();
    socle::charger_projet(&db, p).await.unwrap();

    // Genre différent → aucune surcharge : les deux voies coexistent.
    let au_repos = fournisseur::pour(&db, p, "commande-test", Moment::Repos)
        .await
        .unwrap();
    assert_eq!(au_repos.len(), 2, "la question du socle doit rester disponible");

    // Et **l'ordre reste une affaire de coût et de moment** (S17/S19), pas de
    // portée : au repos la question passe devant (elle ne coûte pas de machine),
    // en exécution le calcul l'emporte (il n'interrompt personne).
    assert_eq!(au_repos[0].genre, "question");
    let en_cours = fournisseur::pour(&db, p, "commande-test", Moment::Execution)
        .await
        .unwrap();
    assert_eq!(en_cours[0].genre, "calcul");
    db.close().await;
}

#[tokio::test]
async fn un_projet_sans_declaration_locale_n_est_pas_une_erreur() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (p, _racine) = projet(&db, "sans").await;
    assert!(socle::charger_projet(&db, p).await.unwrap().is_none());
    db.close().await;
}

// ── 3. Aucun fichier ne peut ajouter un verbe ───────────────────────────────

#[tokio::test]
async fn un_projet_ne_peut_pas_ajouter_un_verbe() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (p, racine) = projet(&db, "verbe").await;

    std::fs::write(
        racine.join(".solo").join("decision.json"),
        r#"{ "verbes": [{ "code": "rm-rf", "libelle": "Tout effacer" }] }"#,
    )
    .unwrap();

    let erreur = socle::charger_projet(&db, p).await.unwrap_err().to_string();
    assert!(erreur.contains("interdite"), "{erreur}");
    assert!(
        erreur.contains("code relu"),
        "le refus doit dire où ça se passe : {erreur}"
    );
    db.close().await;
}

/// Le corollaire : une **étape** de recette locale ne peut citer qu'un verbe du
/// registre fermé. La frontière tient à deux endroits, pas un.
#[tokio::test]
async fn une_recette_locale_ne_peut_pas_citer_un_verbe_invente() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (p, racine) = projet(&db, "etape").await;

    std::fs::write(
        racine.join(".solo").join("decision.json"),
        r#"{ "recettes": [
              { "code": "deployer", "produit": "script-lancement",
                "etapes": [{ "verbe": "tout-supprimer", "arguments": {} }] }
            ] }"#,
    )
    .unwrap();

    let erreur = socle::charger_projet(&db, p).await.unwrap_err().to_string();
    assert!(erreur.contains("tout-supprimer"), "{erreur}");
    assert!(recette::obtenir(&db, "deployer").await.unwrap().is_none());
    db.close().await;
}

/// Une déclaration locale visant un concept inexistant est refusée : le
/// vocabulaire reste global, et un projet ne l'étend pas en passant.
#[tokio::test]
async fn une_declaration_locale_ne_contourne_pas_le_vocabulaire() {
    let db = base().await;
    socle::amorcer(&db).await.unwrap();
    let (p, racine) = projet(&db, "vocab").await;

    std::fs::write(
        racine.join(".solo").join("decision.json"),
        r#"{ "fournisseurs": [
              { "concept": "cle-api-secrete", "genre": "question",
                "cout_machine": 0, "cout_attention": 1 }
            ] }"#,
    )
    .unwrap();

    let erreur = socle::charger_projet(&db, p).await.unwrap_err().to_string();
    assert!(erreur.contains("cle-api-secrete"), "{erreur}");
    db.close().await;
}

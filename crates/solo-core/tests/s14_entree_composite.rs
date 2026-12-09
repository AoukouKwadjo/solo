//! Test de session **S14** — phase D, tâche d'idéation `archi-entree-composite`.
//!
//! Spécimen 3, le dernier. Attendu de l'idéation : **« liens internes résolus
//! comme des alias »**, et le lot compte pour **une entrée**, jamais pour N
//! fichiers.
//!
//! Ce fichier porte aussi le **critère de sortie du Socle** :
//!
//! > « Fichier, saisie sans nom, tableur multi-éléments et lot cohésif entrent
//! > tous sans exception ni contournement. Attendu : aucune règle propre à un
//! > seul cas. »
//!
//! D'où le dernier test, `les_quatre_formes_entrent_dans_le_meme_projet`, qui
//! est le seul de la campagne à ne rien vérifier de neuf : il vérifie que rien
//! n'a été gagné au prix d'une exception.

use solo_core::db::{self, Db};
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service::{self as projets, Composite, Membre};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s14_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier).unwrap();
    db::connect(&dossier.join("solo.db")).await.unwrap()
}

async fn projet(db: &Db) -> (i64, std::path::PathBuf) {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let racine = std::env::temp_dir().join(format!("solo_s14_projet_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(racine.join(".solo")).unwrap();
    let id = projets::creer_projet(
        db,
        &NouveauProjet {
            nom: "Composite".into(),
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

fn membre(nom: &str, references: &[&str]) -> Membre {
    Membre {
        nom: nom.into(),
        type_code: Some("page".into()),
        contenu: format!("contenu de {nom}"),
        props: None,
        references: references.iter().map(|r| r.to_string()).collect(),
    }
}

fn site(nom: &str) -> Composite {
    Composite {
        nom: nom.into(),
        type_code: None,
        description: "deux pages et une feuille de style".into(),
        membres: vec![
            membre("index", &["style", "contact"]),
            membre("contact", &["style"]),
            membre("style", &[]),
        ],
    }
}

// ── « Le lot compte pour une entrée » ───────────────────────────────────────

#[tokio::test]
async fn un_lot_entre_en_une_fois_avec_sa_racine() {
    let db = base().await;
    let (p, _r) = projet(&db).await;

    let entree = projets::ingerer_composite(&db, p, &site("site-vitrine"))
        .await
        .unwrap();
    assert_eq!(entree.elements, 4, "1 racine + 3 membres");
    assert_eq!(entree.liens, 3);

    let ingestions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ingestion WHERE projet_id = ?")
        .bind(p)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(ingestions, 1, "un lot = une entrée, jamais N fichiers");

    // Les membres pendent à la racine : le lot reste un objet, pas trois
    // éléments qui se trouvaient là en même temps.
    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    let racine = elements
        .iter()
        .find(|e| e.cle.as_deref() == Some("site-vitrine"))
        .unwrap();
    assert_eq!(
        elements.iter().filter(|e| e.parent_id == Some(racine.id)).count(),
        3
    );
    db.close().await;
}

// ── « Liens internes résolus comme des alias » ──────────────────────────────

#[tokio::test]
async fn les_membres_se_referencent_entre_eux() {
    let db = base().await;
    let (p, _r) = projet(&db).await;

    projets::ingerer_composite(&db, p, &site("site-vitrine"))
        .await
        .unwrap();

    let liens: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.cle, c.cle FROM element_relation r \
         JOIN element_connaissance s ON s.id = r.source_id \
         JOIN element_connaissance c ON c.id = r.cible_id \
         ORDER BY s.cle, c.cle",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        liens,
        vec![
            ("site-vitrine/contact".to_string(), "site-vitrine/style".to_string()),
            ("site-vitrine/index".to_string(), "site-vitrine/contact".to_string()),
            ("site-vitrine/index".to_string(), "site-vitrine/style".to_string()),
        ]
    );
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}

/// L'espace de noms, éprouvé : deux lots ont chacun un `index` et un `style`.
/// Sans préfixe, le second écraserait le premier — ou, depuis S13, se ferait
/// refuser sa désignation et perdrait tous ses liens.
#[tokio::test]
async fn deux_lots_aux_membres_homonymes_ne_se_melangent_pas() {
    let db = base().await;
    let (p, _r) = projet(&db).await;

    projets::ingerer_composite(&db, p, &site("site-a")).await.unwrap();
    projets::ingerer_composite(&db, p, &site("site-b")).await.unwrap();

    // 2 racines + 6 membres, aucune désignation en conflit.
    assert_eq!(projets::lister_connaissance(&db, p).await.unwrap().len(), 8);
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);

    // Et surtout : aucun lien ne traverse la frontière des deux lots.
    let croises: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM element_relation r \
         JOIN element_connaissance s ON s.id = r.source_id \
         JOIN element_connaissance c ON c.id = r.cible_id \
         WHERE substr(s.cle, 1, 6) <> substr(c.cle, 1, 6)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(croises, 0, "un lien a traversé l'espace de noms");
    db.close().await;
}

#[tokio::test]
async fn une_reference_vers_un_membre_absent_laisse_une_trace() {
    let db = base().await;
    let (p, _r) = projet(&db).await;

    let mut lot = site("site-troue");
    lot.membres[0].references.push("mentions-legales".into());
    projets::ingerer_composite(&db, p, &lot).await.unwrap();

    let anomalies = solo_core::anomalie::lister(&db, p).await.unwrap();
    let a = anomalies
        .iter()
        .find(|a| a.genre == solo_core::anomalie::LIEN_ORPHELIN)
        .expect("la référence morte doit être consignée");
    assert_eq!(a.code, "site-troue/mentions-legales");
    assert!(a.detail.contains("n'a pas été créé"));

    // Ajouter le membre manquant fait disparaître l'anomalie : le signal
    // s'éteint, sinon la liste cesse d'être lue (leçon de S10).
    let mut repare = lot.clone();
    repare.membres.push(membre("mentions-legales", &[]));
    projets::ingerer_composite(&db, p, &repare).await.unwrap();
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}

/// Ré-entrer un lot ne doit rien dupliquer — **et ne doit rien renuméroter**.
///
/// C'est ce test qui a montré que la garantie d'identité de S5 ne tenait que
/// pour les racines : les enfants désignés étaient supprimés puis réinsérés à
/// chaque entrée, avec un `uid` neuf et sans leurs relations (CASCADE).
#[tokio::test]
async fn reentrer_le_meme_lot_ne_duplique_ni_element_ni_lien() {
    let db = base().await;
    let (p, _r) = projet(&db).await;

    projets::ingerer_composite(&db, p, &site("site-vitrine")).await.unwrap();
    let avant: Vec<(Option<String>, String)> = projets::lister_connaissance(&db, p)
        .await
        .unwrap()
        .into_iter()
        .map(|e| (e.cle, e.uid))
        .collect();

    let deuxieme = projets::ingerer_composite(&db, p, &site("site-vitrine"))
        .await
        .unwrap();
    // Aucun lien *nouveau* : ils existaient déjà, et leurs extrémités aussi.
    assert_eq!(deuxieme.liens, 0);

    let apres: Vec<(Option<String>, String)> = projets::lister_connaissance(&db, p)
        .await
        .unwrap()
        .into_iter()
        .map(|e| (e.cle, e.uid))
        .collect();
    assert_eq!(avant, apres, "une identité a changé en ré-entrant le lot");
    assert_eq!(apres.len(), 4);
    let relations: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM element_relation")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(relations, 3);
    db.close().await;
}

// ── Critère de sortie du Socle : le contrat tient sur quatre formes ─────────

/// Les quatre sources entrent **dans le même projet**, par la même porte, sans
/// qu'aucune n'ait de règle à elle. C'est le critère de sortie du thème Socle,
/// et le seul test de la campagne dont l'échec voudrait dire que tout le reste
/// a été payé trop cher.
#[tokio::test]
async fn les_quatre_formes_entrent_dans_le_meme_projet() {
    use solo_core::projects::service::{Colonne, Mapping, Saisie};

    let db = base().await;
    let (p, racine) = projet(&db).await;

    // 1. un fichier `.solo/`
    std::fs::write(
        racine.join(".solo").join("fiche.md"),
        "---\ntitre: Fiche\n---\n\nLe projet.\n",
    )
    .unwrap();
    projets::ingerer_projet(&db, p).await.unwrap();

    // 2. une saisie, sans nom ni emplacement
    projets::saisir(
        &db,
        p,
        &Saisie {
            texte: "une idée notée à la volée".into(),
            code: Some("idee-volante".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    // 3. un tableur : une entrée, plusieurs éléments
    projets::importer_tableur(
        &db,
        p,
        "id;titre\nt1;Première\nt2;Seconde\n",
        &Mapping {
            type_code: "tache".into(),
            separateur: Some(";".into()),
            colonne_cle: Some("id".into()),
            colonne_corps: None,
            concepts_requis: false,
            colonnes: vec![Colonne {
                colonne: "titre".into(),
                vers: "titre".into(),
            }],
        },
    )
    .await
    .unwrap();

    // 4. un lot cohésif dont les membres se référencent
    projets::ingerer_composite(&db, p, &site("site-vitrine"))
        .await
        .unwrap();

    let elements = projets::lister_connaissance(&db, p).await.unwrap();
    assert_eq!(elements.len(), 1 + 1 + 2 + 4);

    // Quatre canaux distincts, tous portés par le **même** attribut ordinaire.
    let canaux: std::collections::BTreeSet<&str> =
        elements.iter().map(|e| e.source.as_str()).collect();
    assert_eq!(
        canaux.into_iter().collect::<Vec<_>>(),
        vec!["composite", "fichier", "saisie", "tableur"]
    );

    // Quatre entrées, une par source : aucune n'a compté ses éléments comme des
    // entrées séparées.
    let ingestions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ingestion WHERE projet_id = ?")
        .bind(p)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(ingestions, 4);

    // Toutes les identités sont distinctes et aucune n'est vide.
    let uids: std::collections::HashSet<&str> = elements.iter().map(|e| e.uid.as_str()).collect();
    assert_eq!(uids.len(), elements.len());
    assert!(elements.iter().all(|e| !e.uid.is_empty()));

    // Et rien ne s'est perdu en chemin.
    assert_eq!(solo_core::anomalie::compter(&db, p).await.unwrap(), 0);
    db.close().await;
}

/// Le corollaire du critère : aucune source n'est nommée dans la porte. Une
/// exception y aurait la forme d'un `if` sur le nom d'un canal.
#[tokio::test]
async fn la_porte_ne_nomme_aucune_source() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let porte =
        std::fs::read_to_string(manifeste.join("src/projects/service/entree.rs")).unwrap();
    // On lit le code seul : les commentaires ont le droit de citer les
    // spécimens, c'est même ainsi qu'on retrouve d'où vient une règle.
    let code: String = porte
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for source in ["\"fichier\"", "\"saisie\"", "\"tableur\"", "\"composite\""] {
        assert!(
            !code.contains(source),
            "la porte teste le canal {source} : c'est une exception propre à une source"
        );
    }
}

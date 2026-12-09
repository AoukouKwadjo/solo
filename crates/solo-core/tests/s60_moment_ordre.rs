//! Test de session **S60** — idéation `intrafassage`, tâches `intra-vue-moment`
//! et `intra-ordre-partage`.
//!
//! « Sans moment, deux coûts non sommables ne donnent pas un ordre mais un front
//! de Pareto : il n'existe alors **aucun optimum**, donc aucun résultat
//! reproductible. »
//!
//! Et la seconde tâche, qui ne construit rien : « n'en écrire aucune copie ».
//! Le test structurel qui la garde est le plus important du fichier.

use solo_core::db::{self, Db};
use solo_core::declencheur;
use solo_core::memoire;
use solo_core::projects::model::NouveauProjet;
use solo_core::projects::service as projets;
use solo_core::registre::{self, NouvelleEntree};
use solo_core::sujet::{self, NouveauSujet};
use solo_core::vue::{self, Ecart, Moment, NouvelleVue};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!(
        "solo_s60_db_{}_{n}_{}",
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
            nom: "Moment".into(),
            chemin: format!("/tmp/s60p-{n}"),
            type_projet: None,
            description: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn sujet_stack(db: &Db) {
    registre::definir(
        db,
        &NouvelleEntree {
            registre: sujet::REGISTRE_GENRE.into(),
            code: "valeur-de-concept".into(),
            libelle: None,
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    sujet::declarer(
        db,
        &NouveauSujet {
            genre: "valeur-de-concept".into(),
            code: "stack".into(),
            libelle: "Stack".into(),
            description: String::new(),
        },
    )
    .await
    .unwrap();
}

fn vue(genre: &str, cible: &str, rendu: i64, attention: i64) -> NouvelleVue {
    NouvelleVue {
        sujet_code: "stack".into(),
        genre: genre.into(),
        cible: cible.into(),
        cout_rendu: rendu,
        cout_attention: attention,
        projet_id: None,
        capacite_requise: None,
        moment_opportun: None,
        condition_opportune: None,
        sujet_opportun: None,
        synthese: false,
        cible_brut: None,
        cran: None,
    }
}

/// **Le moment décisif de la tâche** : l'ordre s'inverse selon le moment, et
/// c'est ce qui rend l'optimum défini.
///
/// Deux vues sur le front de Pareto — aucune n'est meilleure sur les deux
/// dimensions. Sans moment, il n'existe aucune raison de préférer l'une.
#[tokio::test]
async fn l_ordre_s_inverse_selon_le_moment() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    // Un graphe : cher à rendre (3), bon marché à lire (1).
    vue::declarer(&db, &vue("visualisation", "carte-graphe", 3, 1)).await.unwrap();
    // Un tableau : gratuit à rendre (0), cher à lire (3).
    vue::declarer(&db, &vue("tableau", "tableau-dense", 0, 3)).await.unwrap();

    let coup = vue::meilleure(&db, p, "stack", Moment::CoupDOeil, &[])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        coup.cible, "carte-graphe",
        "au coup d'œil l'attention est rare : la vue la moins chère à lire gagne"
    );

    let examen = vue::meilleure(&db, p, "stack", Moment::Examen, &[])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        examen.cible, "tableau-dense",
        "à l'examen l'attention est disponible : c'est la machine qu'on épargne"
    );
}

/// **Le test qui porte `intra-ordre-partage`.**
///
/// La règle de comparaison n'existe qu'à un seul endroit. `vue::ordre` délègue,
/// il ne compare pas — donc son corps ne doit contenir aucune comparaison de
/// coûts, et aucun `match` sur le moment.
///
/// > « Une règle recopiée diverge, et sa divergence ne se constate que le jour
/// > où deux écrans classent différemment la même chose. »
#[test]
fn la_regle_d_ordre_n_est_ecrite_qu_une_fois() {
    let source = include_str!("../src/vue.rs");

    // Le corps de `vue::ordre`, commentaires exclus.
    let corps: String = source
        .lines()
        .skip_while(|l| !l.contains("pub fn ordre(moment: Moment"))
        .take_while(|l| !l.contains("pub fn classer"))
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        corps.contains("fournisseur::ordre_couts"),
        "vue::ordre doit déléguer à la règle existante"
    );
    for copie in [
        "cout_rendu.cmp",
        "cout_attention.cmp",
        "match moment",
        "Moment::CoupDOeil =>",
    ] {
        assert!(
            !corps.contains(copie),
            "`{copie}` dans vue::ordre : la règle serait écrite une seconde fois"
        );
    }

    // Et une seule traduction, de deux lignes, isolée dans `en_arbitrage`.
    assert_eq!(
        source.matches("fournisseur::Moment::Execution").count(),
        1,
        "la correspondance entre les deux vocabulaires de moment doit vivre à un \
         seul endroit"
    );
}

/// Le classement est **déterministe** : deux vues de coûts identiques gardent
/// le même ordre d'une résolution à l'autre.
///
/// L'idéation l'exige — même contexte, mêmes capacités, même écran, toujours.
/// Un départage instable produirait deux interfaces pour un seul état.
#[tokio::test]
async fn deux_vues_equivalentes_gardent_un_ordre_stable() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    vue::declarer(&db, &vue("visualisation", "b-carte", 1, 1)).await.unwrap();
    vue::declarer(&db, &vue("visualisation", "a-carte", 1, 1)).await.unwrap();
    vue::declarer(&db, &vue("tableau", "c-table", 1, 1)).await.unwrap();

    let attendu: Vec<String> = vue::classees(&db, p, "stack", Moment::Examen, &[])
        .await
        .unwrap()
        .into_iter()
        .map(|j| j.vue.cible)
        .collect();

    for _ in 0..5 {
        let obtenu: Vec<String> = vue::classees(&db, p, "stack", Moment::Examen, &[])
            .await
            .unwrap()
            .into_iter()
            .map(|j| j.vue.cible)
            .collect();
        assert_eq!(obtenu, attendu, "l'ordre doit être reproductible");
    }
}

/// L'opportunité **écarte**, le coût **classe** — et ce n'est pas la même chose.
///
/// Une vue chère reste choisissable quand rien de mieux n'existe. Une vue
/// inopportune ne l'est pas, même seule.
#[tokio::test]
async fn une_vue_inopportune_est_ecartee_meme_seule() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    let mut seulement_a_l_examen = vue("tableau", "tableau-dense", 0, 3);
    seulement_a_l_examen.moment_opportun = Some("examen".into());
    vue::declarer(&db, &seulement_a_l_examen).await.unwrap();

    assert!(
        vue::meilleure(&db, p, "stack", Moment::CoupDOeil, &[])
            .await
            .unwrap()
            .is_none(),
        "hors de son moment, une vue est écartée même si c'est la seule"
    );
    assert!(
        vue::meilleure(&db, p, "stack", Moment::Examen, &[])
            .await
            .unwrap()
            .is_some()
    );
}

/// **Rien n'est masqué** : une vue écartée est rendue avec sa raison.
///
/// C'est la condition pour que la dégradation puisse faire son travail — elle ne
/// peut pas décider quoi montrer à la place sur une liste amputée.
#[tokio::test]
async fn une_vue_ecartee_est_rendue_avec_sa_raison() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    let mut riche = vue("visualisation", "carte-graphe", 3, 1);
    riche.capacite_requise = Some("graphe-interactif".into());
    vue::declarer(&db, &riche).await.unwrap();

    let jugees = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[]).await.unwrap();
    assert_eq!(jugees.len(), 1, "la vue écartée reste dans la liste");
    assert_eq!(
        jugees[0].ecart,
        Some(Ecart::CapaciteAbsente("graphe-interactif".into())),
        "et elle dit pourquoi elle est écartée"
    );
}

/// **La troisième dimension** : l'état du projet décide de l'opportunité.
///
/// Et elle réutilise le vocabulaire des déclencheurs (S29) au lieu d'en inventer
/// un second — « le crochet temporel existe déjà en trois endroits du dépôt, et
/// aucun n'a jamais servi à l'affichage ».
#[tokio::test]
async fn l_etat_du_projet_rend_une_vue_opportune() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;

    let mut si_inconnu = vue("mention", "cta-declarer", 0, 0);
    si_inconnu.condition_opportune = Some("concept-inconnu".into());
    si_inconnu.sujet_opportun = Some("stack".into());
    vue::declarer(&db, &si_inconnu).await.unwrap();

    // Tant que la valeur est inconnue, l'appel à l'action a un sens.
    let jugees = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[]).await.unwrap();
    assert!(jugees[0].ecart.is_none(), "concept inconnu → la vue est opportune");

    // Une fois connue, il n'en a plus. Le concept doit être déclaré avant d'être
    // noté — refus de S15, et il vaut aussi pour un test.
    solo_core::concept::declarer(
        &db,
        &solo_core::concept::NouveauConcept {
            code: "stack".into(),
            libelle: Some("Stack technique".into()),
            description: None,
            ordre: 0,
        },
    )
    .await
    .unwrap();
    memoire::noter(&db, p, "stack", "Rust + Tauri", "test").await.unwrap();
    let jugees = vue::classees(&db, p, "stack", Moment::CoupDOeil, &[]).await.unwrap();
    assert!(
        matches!(jugees[0].ecart, Some(Ecart::NonOpportune(_))),
        "concept connu → l'appel à le déclarer est du bruit, pas une information"
    );
}

/// Une condition d'opportunité hors du vocabulaire fermé est refusée.
#[tokio::test]
async fn une_condition_inconnue_est_refusee() {
    let db = base().await;
    sujet_stack(&db).await;

    let mut fautive = vue("mention", "badge", 0, 0);
    fautive.condition_opportune = Some("il-fait-beau".into());
    fautive.sujet_opportun = Some("stack".into());

    let message = vue::declarer(&db, &fautive).await.unwrap_err().to_string();
    assert!(message.contains("condition d'opportunité inconnue"), "{message}");
    for connue in declencheur::CONDITIONS.iter().map(|c| c.code) {
        assert!(
            message.contains(connue),
            "le refus doit nommer les conditions connues, il manque « {connue} »"
        );
    }
}

/// Une condition déclarée sans sujet est refusée : elle serait vraie ou fausse
/// au hasard.
#[tokio::test]
async fn une_condition_sans_sujet_est_refusee() {
    let db = base().await;
    sujet_stack(&db).await;

    let mut fautive = vue("mention", "badge", 0, 0);
    fautive.condition_opportune = Some("concept-inconnu".into());
    let message = vue::declarer(&db, &fautive).await.unwrap_err().to_string();
    assert!(message.contains("attend un sujet"), "{message}");
    assert!(
        message.contains("concept"),
        "le refus doit dire quel genre de sujet : {message}"
    );
}

/// Le classement est une **fonction pure** : elle trie sans base.
///
/// Cela vaut d'être vérifié — une règle d'ordre qui lit la base ne peut plus
/// être rejouée sur des coûts corrigés (`intra-vue-mesure`) sans refaire un
/// aller-retour, et deviendrait un goulot au lieu d'un tri.
#[tokio::test]
async fn classer_est_pur() {
    let db = base().await;
    sujet_stack(&db).await;
    let p = projet(&db).await;
    vue::declarer(&db, &vue("visualisation", "carte", 3, 1)).await.unwrap();
    vue::declarer(&db, &vue("tableau", "table", 0, 3)).await.unwrap();

    let mut vues = vue::pour_sujet(&db, p, "stack").await.unwrap();
    vue::classer(Moment::CoupDOeil, &mut vues);
    assert_eq!(vues[0].cible, "carte");
    vue::classer(Moment::Examen, &mut vues);
    assert_eq!(vues[0].cible, "table");
}

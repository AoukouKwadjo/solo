//! Test de session **S34** — phase D, tâche `archi-classe-operation`.
//!
//! « Regrouper les opérations en trois classes — immédiat, court, long — chacune
//! portant un seuil **fixe, déclaré, jamais recalculé depuis la mesure**. Chaque
//! verbe et chaque recette déclare sa classe ; **sans classe, refus au
//! registre**. Le seuil décide du **régime avant d'exécuter** : au-delà de la
//! classe longue, l'opération part en file au lieu de bloquer l'écran. »
//!
//! C'est la vague que l'idéation décrit comme « la moins visible et la plus
//! importante » : elle ne crée aucune fonctionnalité — elle empêche l'outil
//! d'être lent **sans que personne ne puisse le dire**.

use solo_core::concept::{self, NouveauConcept};
use solo_core::db::{self, Db};
use solo_core::operation::{self, Regime};
use solo_core::recette::{self, Etape, Ingredient, NouvelleRecette};

static COMPTEUR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn base() -> Db {
    let n = COMPTEUR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dossier = std::env::temp_dir().join(format!("solo_s34_db_{}_{n}_{}", std::process::id(), solo_core::identite::nouvel_uid()));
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

async fn recette_classee(
    db: &Db,
    code: &str,
    classe: &str,
) -> solo_core::error::AppResult<()> {
    recette::declarer(
        db,
        &NouvelleRecette {
            code: code.into(),
            libelle: None,
            description: None,
            produit: "produit".into(),
            ingredients: vec![Ingredient {
                concept: "a".into(),
                requis: true,
                ordre: 1,
            }],
            etapes: vec![Etape {
                verbe: "noter-valeur".into(),
                arguments: serde_json::json!({}),
                ordre: 1,
            }],
            classe: classe.into(),
        },
    )
    .await
    .map(|_| ())
}

// ── Sans classe, refus ──────────────────────────────────────────────────────

#[tokio::test]
async fn une_recette_sans_classe_est_refusee() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;

    let erreur = recette_classee(&db, "sans-classe", "").await.unwrap_err().to_string();
    assert!(erreur.contains("classe d'opération manquante"), "{erreur}");
    // Le refus dit **ce qu'on ne pourrait pas décider** sans elle.
    assert!(erreur.contains("bloquer l'écran"), "{erreur}");
    assert!(recette::lister(&db).await.unwrap().is_empty());
    db.close().await;
}

#[tokio::test]
async fn une_classe_inventee_est_refusee_avec_les_trois() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;

    let erreur = recette_classee(&db, "eternelle", "eternel")
        .await
        .unwrap_err()
        .to_string();
    assert!(erreur.contains("eternel"), "{erreur}");
    for c in ["immediat", "court", "long"] {
        assert!(erreur.contains(c), "les trois classes doivent être proposées : {erreur}");
    }
    // Et le refus dit pourquoi il n'y en a pas une quatrième.
    assert!(erreur.contains("trois régimes suffisent"), "{erreur}");
    db.close().await;
}

/// Pour les **verbes**, la garantie est plus forte qu'un refus : le champ est
/// obligatoire dans un tableau `const`, donc un verbe sans classe **ne compile
/// pas**. Ce test vérifie que chacune est valide.
#[tokio::test]
async fn chaque_verbe_porte_une_classe_valide() {
    for v in solo_core::verbe::tous() {
        let classe = operation::classe(v.classe)
            .unwrap_or_else(|| panic!("classe inconnue « {} » pour le verbe {}", v.classe, v.code));
        // Un verbe irréversible qui serait « immédiat » n'est pas une faute en
        // soi ; ce qu'on vérifie, c'est que la classe existe et a un seuil.
        assert!(classe.seuil_ms > 0);
    }
}

// ── Les seuils ne se mesurent pas ───────────────────────────────────────────

/// **Le piège que l'idéation désamorce.** Un seuil dérivé de la mesure s'adapte
/// à la dégradation : l'outil devient lent, le seuil monte, et plus rien ne
/// dépasse jamais. Une lenteur qui se normalise ne peut plus être signalée.
#[tokio::test]
async fn les_seuils_sont_des_constantes_du_code() {
    let manifeste = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(manifeste.join("src/operation.rs")).unwrap();

    assert!(
        source.contains("pub const CLASSES: &[Classe]"),
        "les classes doivent rester une constante du binaire"
    );
    // On lit le **code seul** : la documentation a le droit de parler de mesure
    // — c'est même là qu'on explique pourquoi on n'en fait pas.
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    // Aucune lecture de base, aucune mesure : le seuil ne se recalcule pas.
    for interdit in ["sqlx::query", "Db", "mesure", "moyenne", "percentile"] {
        assert!(
            !code.contains(interdit),
            "les seuils regardent « {interdit} » : ils se recalculeraient depuis la mesure"
        );
    }
}

#[tokio::test]
async fn les_trois_classes_ont_des_seuils_croissants() {
    let mut precedent = 0;
    for c in operation::CLASSES {
        assert!(c.seuil_ms > precedent);
        precedent = c.seuil_ms;
    }
    assert_eq!(operation::CLASSES.len(), 3);
    assert_eq!(operation::classe("immediat").unwrap().seuil_ms, 100);
    assert_eq!(operation::classe("long").unwrap().seuil_ms, 30_000);
}

// ── Le régime est décidé avant d'exécuter ───────────────────────────────────

#[tokio::test]
async fn seule_la_classe_longue_part_en_file() {
    assert_eq!(operation::regime("immediat"), Regime::Direct);
    assert_eq!(operation::regime("court"), Regime::Direct);
    assert_eq!(operation::regime("long"), Regime::File);
}

/// La classe est **portée par la recette**, donc consultable sans rien exécuter.
#[tokio::test]
async fn la_classe_declaree_est_relue_telle_quelle() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_classee(&db, "rapide", "immediat").await.unwrap();
    recette_classee(&db, "lente", "long").await.unwrap();

    let rapide = recette::obtenir(&db, "rapide").await.unwrap().unwrap();
    let lente = recette::obtenir(&db, "lente").await.unwrap().unwrap();
    assert_eq!(rapide.recette.classe, "immediat");
    assert_eq!(lente.recette.classe, "long");
    assert_eq!(operation::regime(&rapide.recette.classe), Regime::Direct);
    assert_eq!(operation::regime(&lente.recette.classe), Regime::File);
    db.close().await;
}

/// Redéclarer corrige la classe : une opération mal classée se répare par la
/// **déclaration**, jamais en bougeant le seuil (`archi-observations-perf` le
/// dira explicitement quand il existera).
#[tokio::test]
async fn redeclarer_corrige_la_classe() {
    let db = base().await;
    declarer(&db, &["a", "produit"]).await;
    recette_classee(&db, "mal-classee", "immediat").await.unwrap();
    recette_classee(&db, "mal-classee", "long").await.unwrap();

    let r = recette::obtenir(&db, "mal-classee").await.unwrap().unwrap();
    assert_eq!(r.recette.classe, "long");
    db.close().await;
}

/// Le socle livré déclare ses classes : sans ça, l'amorçage échouerait au
/// premier démarrage — et c'est le pire moment pour découvrir un oubli.
#[tokio::test]
async fn le_socle_embarque_declare_ses_classes() {
    let db = base().await;
    solo_core::socle::amorcer(&db).await.unwrap();

    for r in recette::lister(&db).await.unwrap() {
        let classe = operation::classe(&r.recette.classe).unwrap_or_else(|| {
            panic!("classe inconnue « {} » pour {}", r.recette.classe, r.recette.code)
        });
        assert!(classe.seuil_ms > 0);
    }
    db.close().await;
}

//! Tests d'intégration de l'infrastructure base de données : on applique les
//! migrations sur une base temporaire réelle et on vérifie le schéma résultant.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use solo_core::db;

// Compteur process-local : garantit un chemin unique par test, sans dépendre de
// la résolution de l'horloge (trop grossière sous Windows pour des tests parallèles).
static COMPTEUR: AtomicU64 = AtomicU64::new(0);

fn temp_db_path() -> PathBuf {
    let n = COMPTEUR.fetch_add(1, Ordering::Relaxed);
    // L'identifiant de processus **est réutilisé** par le système : au bout de
    // quelques dizaines d'exécutions, un test retombait sur la base laissée par
    // une exécution précédente et échouait sur une contrainte d'unicité — un
    // faux négatif parfaitement déroutant. Une identité aléatoire par appel
    // supprime la classe entière.
    let dir = std::env::temp_dir().join(format!(
        "solo_test_{}_{n}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("solo.db")
}

#[tokio::test]
async fn migrations_appliquent_le_schema() {
    let path = temp_db_path();
    let pool = db::connect(&path).await.unwrap();

    // 49 tables métier (hors internes sqlx/sqlite) : 20 du schéma initial
    // + `media` (0002) + `bd_audit_snapshot` (0003) + `vault_secret` (0004)
    // + `dossier` (0005) + `element_relation` (0006) + `projet_dossier` (0007)
    // + `registre_entree` (0010) + `alias` (0011) + `anomalie` (0012)
    // + `recette`, `recette_ingredient` et `memoire` (0013) + `fournisseur`
    // (0014) + `recette_etape` (0015)
    // + `sollicitation` (0016)
    // + `observation` (0019)
    // + `declencheur` (0020)
    // + `validite` (0021)
    // + `canal` (0022)
    // + `journal` (0024)
    // + `mesure` (0025)
    // + `horloge` (0028)
    // + `abonne` (0029)
    // + `reaction` (0030)
    // + `execution` (0031)
    // + `agent_connu` et `action_deportee` (0032)
    // + `asset` (0033)
    // + `elagage` (0035).
    //
    // Puis l'idéation `intrafassage` — la couche de présentation :
    // + `groupe_projet` et `groupe_projet_membre` (0036)
    // + `module_graphique` et `contexte_global` (0037)
    // + `sujet_presentable` (0038)
    // + `vue` (0039)
    // + `vue_membre` (0041)
    // + `page_declaree` et `page_composant` (0042)
    // + `resolution` (0043)
    // + `invitation_regle` et `invitation` (0045)
    // + `usage` (0046)
    // + `proposition_organisation` (0047)
    // + `appareil` (0050) + `commande_en_attente` (0051)
    // + `appareil_projet` (0053).
    //
    // Les migrations 0017, 0018, 0026, 0027, 0034, 0040 et 0044 n'ajoutent que des
    // colonnes et des index. Les migrations
    // 0008 et 0009 n'ajoutent que des colonnes, des index et des déclencheurs.
    let (nb_tables,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM sqlite_master \
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        nb_tables, 66,
        "schéma = 20 initiales + media + bd_audit_snapshot + vault_secret + dossier \
         + element_relation + projet_dossier + registre_entree + alias + anomalie \
         + recette + recette_ingredient + memoire + fournisseur + recette_etape + sollicitation + observation + declencheur + validite + canal + journal + mesure + horloge + abonne + reaction + execution + agent_connu + action_deportee + asset + elagage \
         + groupe_projet + groupe_projet_membre + module_graphique + contexte_global \
         + sujet_presentable + vue + vue_membre + page_declaree + page_composant + resolution + invitation_regle + invitation + usage + proposition_organisation + appareil + commande_en_attente"
    );

    // La table cœur doit exister.
    let (existe,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'element_connaissance'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(existe, 1);

    pool.close().await;
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[tokio::test]
async fn integrite_referentielle_active() {
    let path = temp_db_path();
    let pool = db::connect(&path).await.unwrap();

    // Insérer un projet, puis un élément de connaissance pointant vers un type
    // inexistant doit échouer (FK ON + RESTRICT) — preuve que foreign_keys est ON.
    // Les deux lignes portent une identité : sans elle le refus viendrait du
    // déclencheur de `archi-id-interne`, et ce test ne prouverait plus rien
    // sur les clés étrangères.
    sqlx::query(
        "INSERT INTO projet (nom, chemin, source_detection, uid) \
         VALUES ('p', '/tmp/p', 'manuel', 'uid-projet-test')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let resultat = sqlx::query(
        "INSERT INTO element_connaissance (projet_id, type_id, valeur, uid) \
         VALUES (1, 999, 'x', 'uid-element-test')",
    )
    .execute(&pool)
    .await;
    let erreur = resultat.unwrap_err().to_string();
    assert!(
        erreur.contains("FOREIGN KEY") || erreur.contains("foreign key"),
        "le refus doit venir de la clé étrangère, pas d'ailleurs : {erreur}"
    );

    pool.close().await;
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

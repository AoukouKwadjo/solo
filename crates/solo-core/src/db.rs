//! Infrastructure base de données : ouvre la base propre de Solo (**SQLite**, en
//! clair) et applique les migrations versionnées. Le **chemin** du fichier est
//! décidé par l'appelant (la fenêtre le prend dans `app_data_dir`) : le cœur ne
//! connaît aucun emplacement système. Les modules métier consomment le
//! `SqlitePool` exposé ici, sans connaître ces détails.
//!
//! **L'exception documentée de la frontière** (`archi-coeur-portable`) : ouvrir
//! un fichier de base est un accès système, mais c'est *l'affaire du magasin*,
//! pas de la logique. Le cœur ne nomme aucun emplacement — l'appelant passe le
//! chemin. Le jour où le magasin de navigateur existera (SQLite-WASM sur OPFS),
//! c'est ce fichier-ci qui aura une seconde implémentation, et lui seul :
//! `MagasinSqlite` (`archi-magasin-contrat`) est déjà l'écran entre les deux.
//! Le seul `std::fs` de ce fichier vit dans l'aide de test.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};

/// Pool de connexions partagé, géré comme état Tauri.
pub type Db = SqlitePool;

/// Ouvre (ou crée) la base SQLite au chemin donné, active l'intégrité
/// référentielle (`PRAGMA foreign_keys`), puis applique les migrations.
pub async fn connect(path: &Path) -> anyhow::Result<Db> {
    // foreign_keys doit être activé par connexion : SQLite ne l'applique pas par
    // défaut, et nos `ON DELETE` en dépendent.
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// Base de test jetable (fichier temporaire unique), migrations appliquées.
/// Aucune dépendance externe : SQLite est embarqué.
///
/// Disponible hors du cœur via la feature `test-support`, pour que les crates
/// clientes (fenêtre, agent) testent contre une vraie base migrée.
#[cfg(any(test, feature = "test-support"))]
pub async fn connect_test() -> Db {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    // L'identifiant de processus **est réutilisé** par le système : au bout de
    // quelques dizaines d'exécutions, un test retombait sur la base laissée par
    // une exécution précédente et échouait sur une contrainte d'unicité
    // (`projet.chemin`). Un échec une fois sur dix, sans rapport avec le code
    // modifié — le genre de faux négatif qui apprend à relancer au lieu de lire.
    let dir = std::env::temp_dir().join(format!(
        "solo_test_{}_{n}_{}",
        std::process::id(),
        crate::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    connect(&dir.join("solo.db")).await.unwrap()
}

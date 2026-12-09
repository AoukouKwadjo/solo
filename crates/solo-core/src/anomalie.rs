//! Ce qui n'est pas entré, et pourquoi — tâche d'idéation `archi-id-validation`.
//!
//! « Arrêter l'entrée et le signaler lorsqu'un code est ambigu, dupliqué ou
//! orphelin, au lieu de le laisser disparaître sans trace. Effort minime, et
//! cela supprime d'un coup la classe de bugs la plus coûteuse à diagnostiquer. »
//!
//! ## Pourquoi c'est la classe de bugs la plus coûteuse
//!
//! Quand une relation écrite à la main n'entre pas, rien ne casse. Le fichier
//! est correct, l'ingestion réussit, l'interface s'affiche — il manque
//! simplement une flèche dans un graphe, ce que personne ne remarque avant des
//! semaines. Puis la question se pose : « pourquoi ce lien n'apparaît pas ? »
//! et il faut relire le fichier, le parseur, la résolution et le rendu pour
//! découvrir qu'un code avait un tiret de trop.
//!
//! Une ligne dans cette table remplace cette demi-journée.
//!
//! ## Ce qu'une anomalie n'est pas
//!
//! Ce n'est **pas une erreur fatale**. L'ingestion continue, les autres
//! éléments entrent. Refuser tout un fichier pour un lien douteux punirait
//! l'auteur au lieu de l'aider. Ce qui change, c'est que le silence devient une
//! trace consultable.

use serde::Serialize;
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Deux éléments du même projet revendiquent la même désignation.
pub const CODE_DUPLIQUE: &str = "code-duplique";
/// Un lien désigne un code que le projet ne connaît pas.
pub const CODE_ORPHELIN: &str = "code-orphelin";
/// Un lien déclare un type de relation hors du vocabulaire.
pub const TYPE_RELATION_INCONNU: &str = "type-relation-inconnu";
/// Un lien **interne à une entrée** qui vise un membre absent du lot. Genre
/// distinct de `CODE_ORPHELIN` : celui-ci se recalcule pour tout le projet à
/// chaque résolution, celui-là appartient à l'entrée qui l'a apporté.
pub const LIEN_ORPHELIN: &str = "lien-orphelin";

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Anomalie {
    pub id: i64,
    pub uid: String,
    pub projet_id: i64,
    pub genre: String,
    pub code: String,
    pub detail: String,
    pub cree_le: String,
    pub maj_le: String,
}

/// Consigne une anomalie. La constater dix fois n'en fait pas dix : on met à
/// jour la date et le détail plutôt que d'empiler des lignes identiques.
pub async fn signaler(
    db: &Db,
    projet_id: i64,
    genre: &str,
    code: &str,
    detail: &str,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO anomalie (uid, projet_id, genre, code, detail) VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(projet_id, genre, code) DO UPDATE SET \
           detail = excluded.detail, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(projet_id)
    .bind(genre)
    .bind(code)
    .bind(detail)
    .execute(db)
    .await?;
    Ok(())
}

/// Les anomalies d'un projet, les plus récemment constatées d'abord.
pub async fn lister(db: &Db, projet_id: i64) -> AppResult<Vec<Anomalie>> {
    let lignes = sqlx::query_as::<_, Anomalie>(
        "SELECT id, uid, projet_id, genre, code, detail, cree_le, maj_le \
         FROM anomalie WHERE projet_id = ? ORDER BY maj_le DESC, genre, code",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// Efface les anomalies d'un genre avant de le recalculer.
///
/// Sans cela, un problème corrigé resterait affiché indéfiniment — et une liste
/// d'anomalies qu'on n'arrive pas à vider finit par n'être plus lue du tout,
/// ce qui annulerait tout le bénéfice.
pub async fn purger(db: &Db, projet_id: i64, genre: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM anomalie WHERE projet_id = ? AND genre = ?")
        .bind(projet_id)
        .bind(genre)
        .execute(db)
        .await?;
    Ok(())
}

/// Efface les anomalies d'un genre **pour certains sujets seulement**.
///
/// Une entrée ne peut pas repartir de l'ardoise vide du projet entier : elle ne
/// sait rien des autres entrées, et effacer leurs constats ferait disparaître des
/// problèmes que personne n'a corrigés. Elle peut en revanche répondre de ce
/// qu'elle apporte — d'où cette purge ciblée, faite juste avant de reconstater.
pub async fn purger_codes(
    db: &Db,
    projet_id: i64,
    genre: &str,
    codes: &[String],
) -> AppResult<()> {
    for code in codes {
        sqlx::query("DELETE FROM anomalie WHERE projet_id = ? AND genre = ? AND code = ?")
            .bind(projet_id)
            .bind(genre)
            .bind(code)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Nombre d'anomalies d'un projet — pour un badge, sans charger la liste.
pub async fn compter(db: &Db, projet_id: i64) -> AppResult<i64> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM anomalie WHERE projet_id = ?")
        .bind(projet_id)
        .fetch_one(db)
        .await?;
    Ok(n)
}

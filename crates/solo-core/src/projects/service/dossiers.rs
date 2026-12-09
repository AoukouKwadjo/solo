//! Dossiers d'organisation du bureau : CRUD de la hiérarchie (`dossier`) et
//! rangement d'un projet dans un dossier (`projet.dossier_id`). Pur regroupement
//! d'affichage — n'écrit rien sur le disque, ne touche ni aux tags ni au vault.

use crate::db::Db;
use crate::error::AppResult;

use super::super::model::Dossier;

const COLONNES: &str = "id, nom, parent_id, ordre, cree_le, role";

/// Un dossier qui appartient à Solo (« Masqué ») ne se renomme ni ne se
/// supprime, et ne reçoit pas de sous-dossier : son sens tient à son rôle.
async fn refuser_si_systeme(db: &Db, id: i64, geste: &str) -> AppResult<()> {
    let role: Option<Option<String>> =
        sqlx::query_scalar("SELECT role FROM dossier WHERE id = ?")
            .bind(id)
            .fetch_optional(db)
            .await?;
    match role.flatten() {
        Some(_) => Err(anyhow::anyhow!(
            "« Masqué » est un dossier de Solo : on ne peut pas {geste}.              Pour faire réapparaître un projet, retire-le de ce dossier."
        )
        .into()),
        None => Ok(()),
    }
}

/// Liste tous les dossiers, ordonnés (racines et enfants confondus ; l'UI
/// reconstruit l'arbre via `parent_id`).
pub async fn lister_dossiers(db: &Db) -> AppResult<Vec<Dossier>> {
    let sql = format!("SELECT {COLONNES} FROM dossier ORDER BY ordre, nom");
    Ok(sqlx::query_as::<_, Dossier>(&sql).fetch_all(db).await?)
}

/// Crée un dossier (racine si `parent_id` est `None`) et le renvoie tel que
/// persisté.
pub async fn creer_dossier(db: &Db, nom: &str, parent_id: Option<i64>) -> AppResult<Dossier> {
    if let Some(parent) = parent_id {
        refuser_si_systeme(db, parent, "y créer un sous-dossier").await?;
    }
    let res = sqlx::query("INSERT INTO dossier (nom, parent_id) VALUES (?, ?)")
        .bind(nom.trim())
        .bind(parent_id)
        .execute(db)
        .await?;
    obtenir(db, res.last_insert_rowid())
        .await?
        .ok_or_else(|| anyhow::anyhow!("dossier introuvable après création").into())
}

/// Renomme un dossier.
pub async fn renommer_dossier(db: &Db, id: i64, nom: &str) -> AppResult<Dossier> {
    refuser_si_systeme(db, id, "le renommer").await?;
    sqlx::query("UPDATE dossier SET nom = ? WHERE id = ?")
        .bind(nom.trim())
        .bind(id)
        .execute(db)
        .await?;
    obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("dossier introuvable").into())
}

/// Supprime un dossier. Les sous-dossiers partent en cascade (FK `ON DELETE
/// CASCADE`) et les projets rangés dedans reviennent à la racine (`ON DELETE
/// SET NULL`).
pub async fn supprimer_dossier(db: &Db, id: i64) -> AppResult<()> {
    refuser_si_systeme(db, id, "le supprimer").await?;
    sqlx::query("DELETE FROM dossier WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Ajoute un projet à un dossier (relation N-N ; un projet peut être dans
/// plusieurs dossiers à la fois). Idempotent.
pub async fn ajouter_projet_dossier(db: &Db, projet_id: i64, dossier_id: i64) -> AppResult<()> {
    sqlx::query("INSERT OR IGNORE INTO projet_dossier (projet_id, dossier_id) VALUES (?, ?)")
        .bind(projet_id)
        .bind(dossier_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Retire un projet d'un dossier (les autres rangements restent).
pub async fn retirer_projet_dossier(db: &Db, projet_id: i64, dossier_id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM projet_dossier WHERE projet_id = ? AND dossier_id = ?")
        .bind(projet_id)
        .bind(dossier_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Remplace l'ensemble des dossiers d'un projet par la liste fournie
/// (liste vide = le remettre à la racine du bureau). Opération atomique.
pub async fn definir_dossiers_projet(
    db: &Db,
    projet_id: i64,
    dossier_ids: &[i64],
) -> AppResult<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM projet_dossier WHERE projet_id = ?")
        .bind(projet_id)
        .execute(&mut *tx)
        .await?;
    for &dossier_id in dossier_ids {
        sqlx::query("INSERT OR IGNORE INTO projet_dossier (projet_id, dossier_id) VALUES (?, ?)")
            .bind(projet_id)
            .bind(dossier_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn obtenir(db: &Db, id: i64) -> AppResult<Option<Dossier>> {
    let sql = format!("SELECT {COLONNES} FROM dossier WHERE id = ?");
    Ok(sqlx::query_as::<_, Dossier>(&sql)
        .bind(id)
        .fetch_optional(db)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::model::NouveauProjet;
    use crate::projects::service::{creer_projet, lister_projets_avec_tags};

    #[tokio::test]
    async fn hierarchie_et_rangement() {
        let db = crate::db::connect_test().await;

        // Racine + sous-dossier.
        let racine = creer_dossier(&db, "Perso", None).await.unwrap();
        let sous = creer_dossier(&db, "Jeux", Some(racine.id)).await.unwrap();
        assert_eq!(sous.parent_id, Some(racine.id));
        // « Masqué » existe d'office (migration 0054) : on compte les dossiers
        // de la personne.
        let siens = |l: Vec<Dossier>| l.into_iter().filter(|d| d.role.is_none()).count();
        assert_eq!(siens(lister_dossiers(&db).await.unwrap()), 2);

        // Ranger un projet dans le sous-dossier.
        let p = creer_projet(
            &db,
            &NouveauProjet {
                nom: "Solo".into(),
                chemin: "/tmp/solo".into(),
                type_projet: None,
                description: None,
            },
        )
        .await
        .unwrap();
        ajouter_projet_dossier(&db, p.id, sous.id).await.unwrap();
        let avec = lister_projets_avec_tags(&db).await.unwrap();
        assert_eq!(avec[0].dossier_ids, vec![sous.id]);

        // Un même projet peut être rangé dans plusieurs dossiers à la fois.
        ajouter_projet_dossier(&db, p.id, racine.id).await.unwrap();
        let multi = lister_projets_avec_tags(&db).await.unwrap();
        assert_eq!(multi[0].dossier_ids.len(), 2);

        // Retirer d'un seul dossier laisse l'autre rangement en place.
        retirer_projet_dossier(&db, p.id, racine.id).await.unwrap();
        let apres_retrait = lister_projets_avec_tags(&db).await.unwrap();
        assert_eq!(apres_retrait[0].dossier_ids, vec![sous.id]);

        // Renommer.
        let maj = renommer_dossier(&db, sous.id, "Jeux vidéo").await.unwrap();
        assert_eq!(maj.nom, "Jeux vidéo");

        // Supprimer la racine → cascade sur le sous-dossier ; le rangement du
        // projet dans le sous-dossier disparaît aussi (FK ON DELETE CASCADE).
        supprimer_dossier(&db, racine.id).await.unwrap();
        assert_eq!(siens(lister_dossiers(&db).await.unwrap()), 0);
        let apres = lister_projets_avec_tags(&db).await.unwrap();
        assert!(apres[0].dossier_ids.is_empty());

        db.close().await;
    }

    /// « Masqué » appartient à Solo : présent d'office, unique, ni renommé, ni
    /// supprimé, ni parent — et on y range un projet comme ailleurs.
    #[tokio::test]
    async fn le_dossier_masque_est_a_solo() {
        let db = crate::db::connect_test().await;
        let masques: Vec<Dossier> = lister_dossiers(&db)
            .await
            .unwrap()
            .into_iter()
            .filter(|d| d.role.as_deref() == Some("masque"))
            .collect();
        assert_eq!(masques.len(), 1);
        let m = &masques[0];
        assert!(renommer_dossier(&db, m.id, "Autre").await.is_err());
        assert!(supprimer_dossier(&db, m.id).await.is_err());
        assert!(creer_dossier(&db, "Sous", Some(m.id)).await.is_err());
        let erreur = supprimer_dossier(&db, m.id).await.unwrap_err().to_string();
        assert!(erreur.contains("retire-le"), "le refus dit comment en sortir : {erreur}");

        let p = creer_projet(
            &db,
            &NouveauProjet {
                nom: "cache".into(),
                chemin: "/tmp/cache".into(),
                type_projet: None,
                description: None,
            },
        )
        .await
        .unwrap();
        ajouter_projet_dossier(&db, p.id, m.id).await.unwrap();
        assert_eq!(lister_projets_avec_tags(&db).await.unwrap()[0].dossier_ids, vec![m.id]);
        db.close().await;
    }
}

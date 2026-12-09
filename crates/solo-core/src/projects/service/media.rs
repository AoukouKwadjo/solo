//! Service de gestion des fichiers gérés par Solo (`media`). Lit un fichier local,
//! l'encode en data URL base64 et le persiste avec ses métadonnées. Sert d'abord
//! l'icône de projet (collection `icone`), mais reste générique (pièces jointes…).

use base64::Engine;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;

use crate::db::Db;
use crate::error::AppResult;

use super::super::model::Media;

const COLONNES_MEDIA: &str =
    "id, projet_id, collection, nom, mime, taille, contenu, cree_le";

/// Devine le type MIME d'après l'extension (formats image supportés).
fn mime_de(ext: &str) -> Option<&'static str> {
    match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "ico" => Some("image/x-icon"),
        _ => None,
    }
}

/// Lit un fichier local et le décrit (nom, mime, taille, data URL base64).
fn lire_fichier(chemin: &str) -> AppResult<(String, String, i64, String)> {
    let p = Path::new(chemin);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let mime = mime_de(&ext)
        .ok_or_else(|| anyhow::anyhow!("format de fichier non supporté : .{ext}"))?;
    let nom = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("fichier")
        .to_string();
    let octets = std::fs::read(chemin).map_err(anyhow::Error::from)?;
    let taille = octets.len() as i64;
    let contenu = format!("data:{mime};base64,{}", STANDARD.encode(&octets));
    Ok((nom, mime.to_string(), taille, contenu))
}

/// Ajoute un média (depuis un fichier local) à un projet (ou global si `None`).
pub async fn ajouter_media(
    db: &Db,
    projet_id: Option<i64>,
    collection: &str,
    chemin: &str,
) -> AppResult<Media> {
    let (nom, mime, taille, contenu) = lire_fichier(chemin)?;
    let res = sqlx::query(
        "INSERT INTO media (projet_id, collection, nom, mime, taille, contenu) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(projet_id)
    .bind(collection)
    .bind(&nom)
    .bind(&mime)
    .bind(taille)
    .bind(&contenu)
    .execute(db)
    .await?;
    let id = res.last_insert_rowid();
    let sql = format!("SELECT {COLONNES_MEDIA} FROM media WHERE id = ?");
    let media = sqlx::query_as::<_, Media>(&sql)
        .bind(id)
        .fetch_one(db)
        .await?;
    Ok(media)
}

/// Liste les médias d'un projet (les plus récents d'abord).
pub async fn lister_media(db: &Db, projet_id: i64) -> AppResult<Vec<Media>> {
    let sql = format!(
        "SELECT {COLONNES_MEDIA} FROM media WHERE projet_id = ? ORDER BY id DESC"
    );
    let medias = sqlx::query_as::<_, Media>(&sql)
        .bind(projet_id)
        .fetch_all(db)
        .await?;
    Ok(medias)
}

/// Supprime un média par son id.
pub async fn supprimer_media(db: &Db, id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM media WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Définit l'icône d'un projet : remplace le média `icone` existant par le
/// nouveau fichier. Renvoie le média créé.
pub async fn definir_icone_projet(db: &Db, projet_id: i64, chemin: &str) -> AppResult<Media> {
    sqlx::query("DELETE FROM media WHERE projet_id = ? AND collection = 'icone'")
        .bind(projet_id)
        .execute(db)
        .await?;
    ajouter_media(db, Some(projet_id), "icone", chemin).await
}

/// Retire l'icône d'un projet (supprime le média `icone`).
pub async fn retirer_icone_projet(db: &Db, projet_id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM media WHERE projet_id = ? AND collection = 'icone'")
        .bind(projet_id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COMPTEUR: AtomicU64 = AtomicU64::new(0);

    async fn pool_test() -> Db {
        let _ = COMPTEUR.fetch_add(1, Ordering::Relaxed);
        crate::db::connect_test().await
    }

    async fn projet_test(db: &Db) -> i64 {
        let res = sqlx::query(
            "INSERT INTO projet (nom, chemin, source_detection, uid) \
             VALUES ('p', '/tmp/p', 'manuel', ?)",
        )
        .bind(crate::identite::nouvel_uid())
        .execute(db)
        .await
        .unwrap();
        res.last_insert_rowid()
    }

    #[tokio::test]
    async fn icone_remplace_et_encode() {
        let db = pool_test().await;
        let pid = projet_test(&db).await;

        // Un PNG minimal valide écrit sur disque.
        let dir = std::env::temp_dir().join(format!("solo_media_src_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("a.png");
        let f2 = dir.join("b.png");
        std::fs::write(&f1, [0x89, 0x50, 0x4e, 0x47]).unwrap();
        std::fs::write(&f2, [0x89, 0x50, 0x4e, 0x47, 0x0d]).unwrap();

        let m1 = definir_icone_projet(&db, pid, f1.to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(m1.collection, "icone");
        assert!(m1.contenu.starts_with("data:image/png;base64,"));

        // Redéfinir remplace : un seul média `icone` subsiste.
        definir_icone_projet(&db, pid, f2.to_str().unwrap())
            .await
            .unwrap();
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM media WHERE projet_id = ? AND collection = 'icone'",
        )
        .bind(pid)
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(n, 1);

        retirer_icone_projet(&db, pid).await.unwrap();
        assert!(lister_media(&db, pid).await.unwrap().is_empty());

        db.close().await;
    }

    #[tokio::test]
    async fn format_non_supporte_rejete() {
        let db = pool_test().await;
        let pid = projet_test(&db).await;
        let dir = std::env::temp_dir().join(format!("solo_media_bad_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("note.txt");
        std::fs::write(&f, b"coucou").unwrap();
        assert!(definir_icone_projet(&db, pid, f.to_str().unwrap())
            .await
            .is_err());
        db.close().await;
    }
}

//! Logique du Vault : chiffre et persiste les secrets, restitue déchiffré.
// SECURITY: la valeur en clair ne vit qu'en mémoire, le temps de l'appel ; en
// base, seul le ciphertext (nonce + chiffre AES-256-GCM) est écrit. On ne logue
// jamais la valeur. Cf. .claude/rules/security.md.

use crate::db::Db;
use crate::error::AppResult;

use super::crypto;
use super::model::SecretMeta;

/// Crée ou met à jour (upsert) un secret **chiffré** d'un projet.
pub async fn definir_secret(
    db: &Db,
    projet_id: i64,
    cle: &str,
    libelle: Option<&str>,
    valeur: &str,
) -> AppResult<()> {
    let (nonce, chiffre) = crypto::chiffrer(valeur)?;
    sqlx::query(
        "INSERT INTO vault_secret (projet_id, cle, libelle, nonce, chiffre) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(projet_id, cle) DO UPDATE SET \
           libelle = excluded.libelle, nonce = excluded.nonce, chiffre = excluded.chiffre, \
           maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(projet_id)
    .bind(cle)
    .bind(libelle)
    .bind(&nonce)
    .bind(&chiffre)
    .execute(db)
    .await?;
    Ok(())
}

/// Renvoie la valeur **déchiffrée** d'un secret.
// SECURITY: retourne la valeur en clair — réservé à l'IPC local (l'app). La
// surface HTTP/MCP (module server) devra exiger un token avant de la renvoyer.
pub async fn obtenir_secret(db: &Db, projet_id: i64, cle: &str) -> AppResult<String> {
    let ligne: Option<(String, String)> = sqlx::query_as(
        "SELECT nonce, chiffre FROM vault_secret WHERE projet_id = ? AND cle = ?",
    )
    .bind(projet_id)
    .bind(cle)
    .fetch_optional(db)
    .await?;
    let (nonce, chiffre) = ligne.ok_or_else(|| anyhow::anyhow!("secret introuvable"))?;
    crypto::dechiffrer(&nonce, &chiffre)
}

/// Liste les secrets d'un projet — **métadonnées seulement** (jamais les valeurs).
pub async fn lister_secrets(db: &Db, projet_id: i64) -> AppResult<Vec<SecretMeta>> {
    let metas = sqlx::query_as::<_, SecretMeta>(
        "SELECT id, projet_id, cle, libelle, maj_le, machine_seulement FROM vault_secret \
         WHERE projet_id = ? ORDER BY cle",
    )
    .bind(projet_id)
    .fetch_all(db)
    .await?;
    Ok(metas)
}

/// Supprime un secret.
pub async fn supprimer_secret(db: &Db, projet_id: i64, cle: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM vault_secret WHERE projet_id = ? AND cle = ?")
        .bind(projet_id)
        .bind(cle)
        .execute(db)
        .await?;
    Ok(())
}

/// Garde une clé sur la machine (`true`), ou la rend lisible par un téléphone
/// jumelé, scellée pour lui (`false`, le défaut).
pub async fn definir_machine_seulement(
    db: &Db,
    projet_id: i64,
    cle: &str,
    machine_seulement: bool,
) -> AppResult<()> {
    let fait = sqlx::query(
        "UPDATE vault_secret SET machine_seulement = ? WHERE projet_id = ? AND cle = ?",
    )
    .bind(machine_seulement)
    .bind(projet_id)
    .bind(cle)
    .execute(db)
    .await?;
    if fait.rows_affected() == 0 {
        return Err(anyhow::anyhow!("secret introuvable").into());
    }
    Ok(())
}

/// Vrai si un téléphone peut lire cette clé : elle existe, et n'est pas
/// gardée sur la machine.
pub async fn lisible_par_appareil(db: &Db, projet_id: i64, cle: &str) -> AppResult<bool> {
    let ligne: Option<(bool,)> = sqlx::query_as(
        "SELECT machine_seulement FROM vault_secret WHERE projet_id = ? AND cle = ?",
    )
    .bind(projet_id)
    .bind(cle)
    .fetch_optional(db)
    .await?;
    Ok(matches!(ligne, Some((false,))))
}

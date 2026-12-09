//! Les appareils jumelés : ce qui autorise un téléphone à joindre l'agent de la
//! machine par le réseau privé (Tailscale).
//!
//! ## Un jeton par appareil, jamais le jeton maître
//!
//! Le jeton maître (`X-Bridge-Token` de la page servie par l'agent) ouvre tout,
//! coffre-fort compris. Un appareil reçoit **le sien** : montré une seule fois
//! (dans le QR code du jumelage), révocable seul, et qui ne donne droit qu'au
//! profil restreint de l'agent — ni runner, ni coffre, ni disque. Le profil est
//! décidé par l'agent ; ce module ne fait que dire **qui** présente le jeton.
//!
//! ## Une empreinte, pas une valeur
//!
//! La base est en clair (décision n° 3) : elle ne garde que l'empreinte SHA-256
//! du jeton. Une copie de `solo.db` ne suffit pas à se faire passer pour un
//! appareil.

use rand::rngs::OsRng;
use rand::RngCore;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::db::Db;
use crate::error::AppResult;

/// Un appareil jumelé — sans son jeton, que la base ne connaît pas.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Appareil {
    pub id: i64,
    pub nom: String,
    pub cree_le: String,
    pub vu_le: Option<String>,
    pub revoque_le: Option<String>,
}

/// Le résultat d'un jumelage : l'appareil, et son jeton **en clair, une fois**.
#[derive(Debug, Clone, Serialize)]
pub struct Jumelage {
    pub appareil: Appareil,
    pub jeton: String,
}

// SECURITY: l'empreinte est ce qui est comparé et stocké ; le jeton lui-même ne
// touche jamais le disque. SHA-256 sans sel suffit ici : le jeton est un aléa de
// 256 bits, pas un mot de passe — il n'y a pas de dictionnaire à protéger.
fn empreinte(jeton: &str) -> String {
    let h = Sha256::digest(jeton.as_bytes());
    h.iter().map(|o| format!("{o:02x}")).collect()
}

// SECURITY: 256 bits tirés de l'aléa du système, comme le jeton maître.
fn nouveau_jeton() -> String {
    let mut octets = [0u8; 32];
    OsRng.fill_bytes(&mut octets);
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

const COLONNES: &str = "id, nom, cree_le, vu_le, revoque_le";

/// Jumelle un appareil : crée son jeton et n'en garde que l'empreinte.
pub async fn jumeler(db: &Db, nom: &str) -> AppResult<Jumelage> {
    let nom = nom.trim();
    if nom.is_empty() {
        return Err(anyhow::anyhow!(
            "un appareil se nomme (« Téléphone de … ») : sinon on ne saura pas lequel révoquer"
        )
        .into());
    }
    let jeton = nouveau_jeton();
    let id = sqlx::query("INSERT INTO appareil (nom, empreinte_jeton) VALUES (?, ?)")
        .bind(nom)
        .bind(empreinte(&jeton))
        .execute(db)
        .await?
        .last_insert_rowid();
    let appareil = obtenir(db, id)
        .await?
        .ok_or_else(|| anyhow::anyhow!("appareil introuvable après jumelage"))?;
    Ok(Jumelage { appareil, jeton })
}

async fn obtenir(db: &Db, id: i64) -> AppResult<Option<Appareil>> {
    Ok(sqlx::query_as::<_, Appareil>(&format!("SELECT {COLONNES} FROM appareil WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await?)
}

/// Tous les appareils, révoqués compris (la trace reste), les plus récents en tête.
pub async fn lister(db: &Db) -> AppResult<Vec<Appareil>> {
    Ok(sqlx::query_as::<_, Appareil>(&format!(
        "SELECT {COLONNES} FROM appareil ORDER BY revoque_le IS NOT NULL, id DESC"
    ))
    .fetch_all(db)
    .await?)
}

/// Révoque un appareil : son jeton cesse d'ouvrir quoi que ce soit, aussitôt.
pub async fn revoquer(db: &Db, id: i64) -> AppResult<()> {
    let n = sqlx::query(
        "UPDATE appareil SET revoque_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE id = ? AND revoque_le IS NULL",
    )
    .bind(id)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(anyhow::anyhow!("aucun appareil actif ne porte cet identifiant").into());
    }
    Ok(())
}

/// Combien d'appareils peuvent encore se présenter. À zéro, la porte réseau
/// de l'agent n'a aucune raison d'être ouverte.
pub async fn actifs(db: &Db) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM appareil WHERE revoque_le IS NULL")
        .fetch_one(db)
        .await?)
}

/// L'appareil qui présente ce jeton, s'il est jumelé et non révoqué — et note
/// qu'il vient de servir (au plus une écriture par minute et par appareil).
// SECURITY: la comparaison se fait sur l'empreinte, par égalité SQL sur une
// colonne indexée UNIQUE. Le temps de réponse ne renseigne pas sur le jeton :
// un attaquant contrôle l'entrée du hachage, pas sa sortie.
pub async fn authentifier(db: &Db, jeton: &str) -> AppResult<Option<Appareil>> {
    if jeton.is_empty() {
        return Ok(None);
    }
    let e = empreinte(jeton);
    let trouve = sqlx::query_as::<_, Appareil>(&format!(
        "SELECT {COLONNES} FROM appareil WHERE empreinte_jeton = ? AND revoque_le IS NULL"
    ))
    .bind(&e)
    .fetch_optional(db)
    .await?;
    if let Some(a) = &trouve {
        sqlx::query(
            "UPDATE appareil SET vu_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ? AND (vu_le IS NULL \
               OR vu_le < strftime('%Y-%m-%dT%H:%M:%fZ','now','-60 seconds'))",
        )
        .bind(a.id)
        .execute(db)
        .await?;
    }
    Ok(trouve)
}

/// Note qu'un appareil a ouvert un projet. Au plus une écriture par minute et
/// par couple : la liste d'un téléphone fait des dizaines de lectures par
/// projet, elles ne doivent pas devenir autant d'écritures. Un projet inconnu
/// (supprimé entre-temps) est ignoré.
pub async fn noter_projet(db: &Db, appareil_id: i64, projet_id: i64) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO appareil_projet (appareil_id, projet_id)          SELECT ?, id FROM projet WHERE id = ?          ON CONFLICT (appareil_id, projet_id) DO UPDATE            SET vu_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')            WHERE vu_le < strftime('%Y-%m-%dT%H:%M:%fZ','now','-60 seconds')",
    )
    .bind(appareil_id)
    .bind(projet_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Pour chaque projet, les appareils **non révoqués** qui l'ont ouvert, par nom.
pub async fn appareils_par_projet(db: &Db) -> AppResult<Vec<(i64, String)>> {
    Ok(sqlx::query_as(
        "SELECT ap.projet_id, a.nom FROM appareil_projet ap          JOIN appareil a ON a.id = ap.appareil_id          WHERE a.revoque_le IS NULL ORDER BY a.nom",
    )
    .fetch_all(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn un_jeton_jumele_authentifie_puis_cesse_a_la_revocation() {
        let db = crate::db::connect_test().await;
        let j = jumeler(&db, "Téléphone").await.unwrap();
        assert_eq!(j.jeton.len(), 64);
        assert_eq!(actifs(&db).await.unwrap(), 1);

        let a = authentifier(&db, &j.jeton).await.unwrap().expect("jeton valide");
        assert_eq!(a.id, j.appareil.id);
        assert!(authentifier(&db, "faux").await.unwrap().is_none());
        assert!(authentifier(&db, "").await.unwrap().is_none());

        revoquer(&db, a.id).await.unwrap();
        assert!(authentifier(&db, &j.jeton).await.unwrap().is_none());
        assert_eq!(actifs(&db).await.unwrap(), 0);
        assert!(revoquer(&db, a.id).await.is_err(), "on ne révoque pas deux fois");
        assert_eq!(lister(&db).await.unwrap().len(), 1, "la trace reste");
    }

    #[tokio::test]
    async fn la_base_ne_garde_jamais_le_jeton() {
        let db = crate::db::connect_test().await;
        let j = jumeler(&db, "Téléphone").await.unwrap();
        let (stocke,): (String,) = sqlx::query_as("SELECT empreinte_jeton FROM appareil")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_ne!(stocke, j.jeton);
        assert_eq!(stocke, empreinte(&j.jeton));
    }

    #[tokio::test]
    async fn un_appareil_sans_nom_est_refuse() {
        let db = crate::db::connect_test().await;
        assert!(jumeler(&db, "  ").await.is_err());
    }
}

/// Enregistre la clé publique de lecture de l'appareil (`vault::lecture`) :
/// celle que son Keystore a créée. La remplacer est permis — l'app la recrée
/// si le Keystore a été effacé.
pub async fn definir_cle_lecture(db: &Db, appareil_id: i64, spki: &str) -> AppResult<()> {
    sqlx::query("UPDATE appareil SET cle_lecture = ? WHERE id = ? AND revoque_le IS NULL")
        .bind(spki.trim())
        .bind(appareil_id)
        .execute(db)
        .await?;
    Ok(())
}

/// La clé publique de lecture de l'appareil, s'il en a enregistré une.
pub async fn cle_lecture(db: &Db, appareil_id: i64) -> AppResult<Option<String>> {
    let ligne: Option<(Option<String>,)> = sqlx::query_as(
        "SELECT cle_lecture FROM appareil WHERE id = ? AND revoque_le IS NULL",
    )
    .bind(appareil_id)
    .fetch_optional(db)
    .await?;
    Ok(ligne.and_then(|(c,)| c).filter(|c| !c.is_empty()))
}

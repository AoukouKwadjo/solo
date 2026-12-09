//! Les canaux de sortie — tâche d'idéation `archi-canal-sortie`.
//!
//! « Déclarer les canaux de sortie — écran, document produit, envoi vers un
//! service tiers — **comme les fournisseurs sont déclarés en entrée**. La
//! symétrie est exacte : un service externe est une **entrée** quand on
//! l'interroge et un **canal** quand on lui parle. »
//!
//! ## Le miroir de `fournisseur`
//!
//! Même clé, même portée, mêmes deux coûts jamais additionnés, même ordre de
//! sollicitation. Seul le sens de la flèche change :
//!
//! ```text
//! fournisseur :  quelque chose  ──▶  Solo
//! canal       :  Solo           ──▶  quelque chose
//! ```
//!
//! Cette symétrie n'est pas une élégance : c'est ce qui fait qu'un service tiers
//! se déclare **deux fois, de la même façon**, une fois dans chaque sens — au
//! lieu d'inventer un troisième objet pour dire « lecture et écriture ».
//!
//! ## Le critère de la frontière
//!
//! > « Ajouter un canal ne doit toucher qu'une table de correspondance ; **s'il
//! > faut modifier les états, la frontière est mal posée**. »
//!
//! C'est un critère, donc c'est un test : `restitution.rs` ne mentionne pas les
//! canaux, et n'a pas eu à changer d'une ligne pour cette session.
//!
//! ## Ce que ce module ne fait pas
//!
//! Il **n'émet pas**. Publier vers un service demande un verbe, et le registre
//! des verbes n'en a pas — en ajouter un demande du code relu (S18). Ici :
//! déclarer, et dire **qui recevrait quoi**. Même découpage qu'en S17 (router
//! sans solliciter) et S29 (évaluer sans déclencher) : la déclaration d'abord,
//! l'action quand elle a un exécutant.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::db::Db;
use crate::error::AppResult;

/// Nom du registre qui porte les genres de canaux.
pub const REGISTRE_GENRE: &str = "genre-canal";

/// Un canal déclaré.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Canal {
    pub id: i64,
    pub uid: String,
    pub concept: String,
    pub genre: String,
    pub cible: Option<String>,
    pub cout_machine: i64,
    pub cout_attention: i64,
    pub projet_id: Option<i64>,
    pub actif: i64,
}

/// Ce qu'il faut fournir pour déclarer un canal.
#[derive(Debug, Clone, Deserialize)]
pub struct NouveauCanal {
    pub concept: String,
    pub genre: String,
    #[serde(default)]
    pub cible: Option<String>,
    pub cout_machine: i64,
    pub cout_attention: i64,
}

const COLONNES: &str = "id, uid, concept, genre, NULLIF(cible, '') AS cible, \
                        cout_machine, cout_attention, projet_id, actif";

/// Déclare (ou corrige) un canal, éventuellement pour un projet seul.
///
/// Les trois refus sont ceux d'un fournisseur, et pour les mêmes raisons :
/// concept non déclaré, genre inconnu, coût hors échelle.
pub async fn declarer_pour(
    db: &Db,
    nouveau: &NouveauCanal,
    portee: Option<i64>,
) -> AppResult<Canal> {
    let concept = nouveau.concept.trim();
    crate::concept::exiger(db, &[concept]).await?;

    let genre = nouveau.genre.trim();
    let genres = crate::registre::codes(db, REGISTRE_GENRE).await?;
    if !genres.iter().any(|g| g == genre) {
        return Err(anyhow::anyhow!(
            "genre de canal inconnu : « {genre} ». Genres déclarés : {}.",
            genres.join(", ")
        )
        .into());
    }
    for (nom, valeur) in [
        ("machine", nouveau.cout_machine),
        ("attention", nouveau.cout_attention),
    ] {
        if !(0..=crate::fournisseur::COUT_MAX).contains(&valeur) {
            return Err(anyhow::anyhow!(
                "coût {nom} hors échelle : {valeur}. Attendu 0..{} \
                 (0 = gratuit, 1 = négligeable, 2 = sensible, 3 = cher).",
                crate::fournisseur::COUT_MAX
            )
            .into());
        }
    }

    let cible = nouveau.cible.as_deref().map(str::trim);
    sqlx::query(
        "INSERT INTO canal (uid, concept, genre, cible, cout_machine, cout_attention, projet_id) \
         VALUES (?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(concept, genre, COALESCE(cible, ''), COALESCE(projet_id, 0)) DO UPDATE SET \
           cout_machine = excluded.cout_machine, cout_attention = excluded.cout_attention, \
           actif = 1, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
    )
    .bind(crate::identite::nouvel_uid())
    .bind(concept)
    .bind(genre)
    .bind(cible.unwrap_or_default())
    .bind(nouveau.cout_machine)
    .bind(nouveau.cout_attention)
    .bind(portee)
    .execute(db)
    .await?;

    let ligne = sqlx::query_as::<_, Canal>(&format!(
        "SELECT {COLONNES} FROM canal \
         WHERE concept = ? AND genre = ? AND COALESCE(cible, '') = ? \
           AND COALESCE(projet_id, 0) = COALESCE(?, 0)"
    ))
    .bind(concept)
    .bind(genre)
    .bind(cible.unwrap_or_default())
    .bind(portee)
    .fetch_one(db)
    .await?;
    Ok(ligne)
}

/// Déclare un canal du socle (valable partout).
pub async fn declarer(db: &Db, nouveau: &NouveauCanal) -> AppResult<Canal> {
    declarer_pour(db, nouveau, None).await
}

/// Retire un canal (désactivation).
pub async fn retirer(db: &Db, id: i64) -> AppResult<()> {
    sqlx::query(
        "UPDATE canal SET actif = 0, maj_le = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Tous les canaux déclarés.
pub async fn lister(db: &Db) -> AppResult<Vec<Canal>> {
    let lignes = sqlx::query_as::<_, Canal>(&format!(
        "SELECT {COLONNES} FROM canal WHERE actif = 1 ORDER BY concept, genre"
    ))
    .fetch_all(db)
    .await?;
    Ok(lignes)
}

/// **Qui recevrait ce concept**, vu depuis un projet.
///
/// Même cascade de portées que les voies d'entrée : socle et projet réunis, et à
/// genre égal celui du projet l'emporte. L'ordre suit le coût — le moins cher en
/// attention d'abord, parce qu'un canal qui interrompt coûte comme une question.
pub async fn destinataires(db: &Db, projet_id: i64, concept: &str) -> AppResult<Vec<Canal>> {
    let lignes = sqlx::query_as::<_, Canal>(&format!(
        "SELECT {COLONNES} FROM canal \
         WHERE concept = ? AND actif = 1 AND (projet_id IS NULL OR projet_id = ?)"
    ))
    .bind(concept.trim())
    .bind(projet_id)
    .fetch_all(db)
    .await?;

    let surcharges: std::collections::HashSet<&str> = lignes
        .iter()
        .filter(|c| c.projet_id.is_some())
        .map(|c| c.genre.as_str())
        .collect();
    let mut retenus: Vec<Canal> = lignes
        .iter()
        .filter(|c| c.projet_id.is_some() || !surcharges.contains(c.genre.as_str()))
        .cloned()
        .collect();

    retenus.sort_by(|a, b| {
        a.cout_attention
            .cmp(&b.cout_attention)
            .then_with(|| a.cout_machine.cmp(&b.cout_machine))
            .then_with(|| a.genre.cmp(&b.genre))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(retenus)
}

/// Les concepts qu'un service donné reçoit **et** fournit.
///
/// La symétrie, rendue interrogeable : un service tiers est une entrée quand on
/// l'interroge et un canal quand on lui parle. Savoir qu'il est les deux évite
/// de le déclarer deux fois sous deux noms.
pub async fn double_sens(db: &Db, cible: &str) -> AppResult<Vec<String>> {
    let codes: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT c.concept FROM canal c \
         JOIN fournisseur f ON f.cible = c.cible AND f.concept = c.concept \
         WHERE c.cible = ? AND c.actif = 1 AND f.actif = 1 ORDER BY c.concept",
    )
    .bind(cible.trim())
    .fetch_all(db)
    .await?;
    Ok(codes)
}

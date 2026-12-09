//! Modèle `Media` — fichier géré/possédé par Solo (miroir de la table `media`,
//! migration 0002). Contenu stocké en data URL base64. Distinct de `fichier`
//! (sources suivies par référence, sans contenu).

use serde::Serialize;
use sqlx::FromRow;

/// Un média tel que stocké en base.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Media {
    pub id: i64,
    pub projet_id: Option<i64>,
    pub collection: String,
    pub nom: String,
    pub mime: String,
    pub taille: i64,
    /// Contenu en data URL base64 (`data:<mime>;base64,…`).
    pub contenu: String,
    pub cree_le: String,
}

//! Structs du domaine Vault : métadonnées d'un secret (jamais la valeur).

use serde::Serialize;
use sqlx::FromRow;

/// Métadonnées d'un secret exposées à l'UI — **sans** la valeur (référence seule).
#[derive(Debug, Serialize, FromRow)]
pub struct SecretMeta {
    pub id: i64,
    pub projet_id: i64,
    pub cle: String,
    pub libelle: Option<String>,
    pub maj_le: String,
    /// Ne sort jamais de la machine, même scellée pour un téléphone.
    pub machine_seulement: bool,
}

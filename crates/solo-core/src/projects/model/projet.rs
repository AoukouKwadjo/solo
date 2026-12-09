//! Modèle `Projet` — miroir de la table `projet` (.claude/design/data-model.md).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Un projet tel que stocké en base.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Projet {
    pub id: i64,
    /// Identité opaque, attribuée à l'entrée et jamais modifiée (cf. `identite`).
    pub uid: String,
    pub nom: String,
    pub chemin: String,
    // `type` est un mot-clé Rust : on mappe explicitement la colonne SQL.
    #[sqlx(rename = "type")]
    #[serde(rename = "type")]
    pub type_projet: Option<String>,
    pub etat: String,
    pub source_detection: String,
    pub description: Option<String>,
    pub derniere_activite_le: Option<String>,
    pub cree_le: String,
    pub maj_le: String,
    /// Dossier d'organisation du bureau (`None` = racine).
    pub dossier_id: Option<i64>,
}

/// Données nécessaires pour créer un projet manuellement depuis l'UI.
#[derive(Debug, Deserialize)]
pub struct NouveauProjet {
    pub nom: String,
    pub chemin: String,
    #[serde(rename = "type", default)]
    pub type_projet: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// Champs modifiables d'un projet. Un champ à `None` est laissé inchangé
/// (mise à jour partielle via COALESCE côté SQL).
#[derive(Debug, Default, Deserialize)]
pub struct ModifProjet {
    #[serde(default)]
    pub nom: Option<String>,
    #[serde(rename = "type", default)]
    pub type_projet: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub etat: Option<String>,
}

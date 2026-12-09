//! Modèle `Dossier` — miroir de la table `dossier` (regroupement d'affichage du
//! bureau, hiérarchique via `parent_id`). Voir `.claude/design/data-model.md`.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Un dossier d'organisation du bureau. `parent_id = None` → dossier racine.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Dossier {
    pub id: i64,
    pub nom: String,
    pub parent_id: Option<i64>,
    pub ordre: Option<i64>,
    pub cree_le: String,
    /// `masque` pour le dossier « Masqué », qui appartient à Solo (ni renommé
    /// ni supprimé) ; `None` pour un dossier de la personne.
    pub role: Option<String>,
}

/// Données pour créer un dossier depuis l'UI.
#[derive(Debug, Deserialize)]
pub struct NouveauDossier {
    pub nom: String,
    #[serde(default)]
    pub parent_id: Option<i64>,
}

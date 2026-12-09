//! Structs du domaine Command Runner.

use serde::Serialize;

/// Résultat d'une commande shell exécutée jusqu'à sa fin.
#[derive(Debug, Serialize)]
pub struct ResultatCommande {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

//! Type d'erreur applicatif partagé, exposé à la frontière IPC.
//!
//! `thiserror` pour le typage (cf. .claude/rules/code-style.md) ; l'impl
//! `Serialize` permet de renvoyer l'erreur telle quelle depuis une commande
//! Tauri vers l'UI.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("erreur base de données: {0}")]
    Db(#[from] sqlx::Error),

    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

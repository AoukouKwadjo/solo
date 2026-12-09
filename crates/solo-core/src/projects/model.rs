//! Structs du domaine Context Engine, un modèle par fichier, miroir des tables
//! de .claude/design/data-model.md.

pub mod dossier;
pub mod element_connaissance;
pub mod media;
pub mod projet;
pub mod tag;

mod session;
mod tache;

pub use dossier::{Dossier, NouveauDossier};
pub use element_connaissance::ElementConnaissance;
pub use media::Media;
pub use projet::{ModifProjet, NouveauProjet, Projet};
pub use tag::{ProjetAvecTags, Tag};

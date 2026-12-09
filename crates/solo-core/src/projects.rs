//! Module 2 — Context Engine.
//!
//! Gère les métadonnées des projets (état, tâches, sessions) et la connaissance
//! ingérée depuis l'IA. Source de vérité = la base propre de Solo (cf. `db`).
//! Ne touche jamais au vault directement — passe par son interface.
//! Voir .claude/rules/architecture.md et .claude/design/data-model.md.
//!
//! Les commandes Tauri correspondantes vivent hors du cœur, dans le crate de la
//! fenêtre : ici, aucune notion d'IPC ni d'interface.

pub mod model;
pub mod service;

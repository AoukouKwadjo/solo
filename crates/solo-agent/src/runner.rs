//! Module 3 — Command Runner.
//!
//! Lance les commandes terminal (création de projet via cmd, installation et
//! lancement des apps : éditeur, Claude CLI, serveurs…). Ne décide jamais seul
//! d'une action sensible — remonte à l'appelant pour confirmation
//! (cf. .claude/rules/architecture.md, security.md).
//!
//! Il vit dans l'agent, et non dans le cœur ni dans la fenêtre : lancer un
//! processus est un accès à la machine. C'est aussi ce qui rendra l'hébergement
//! en ligne acceptable — le même binaire, déployé sur un serveur, n'exposera pas
//! ce module.

pub mod model;
pub mod service;
// Les commandes dont on suit la sortie en temps réel (onglet Lancement › Exécution).
pub mod sessions;

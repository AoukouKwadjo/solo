//! Cœur de Solo : le modèle, la connaissance, le coffre-fort et l'accès au
//! magasin.
//!
//! Ne connaît ni Tauri, ni l'IPC, ni l'interface. Les clients (la fenêtre
//! desktop aujourd'hui, `solo-agent` et le navigateur ensuite) l'appellent ;
//! lui n'appelle personne. Voir `.claude/rules/architecture.md` et
//! `.solo/idee/techno/architecture-noyau.md`.
//!
//! Ce qui n'est **pas** ici, et n'y viendra pas : le lancement de processus
//! (`runner`), la surface HTTP/MCP, les commandes IPC.
//!
//! ## La frontière (`archi-coeur-portable`)
//!
//! Ce qui touche le système — disque, gestionnaire de secrets — vit derrière la
//! **porte de compilation `systeme-natif`**, activée par défaut. Sans elle, le
//! cœur compile quand même : c'est la preuve, rejouée à chaque `cargo check
//! -p solo-core --no-default-features`, que la logique (modèle, identité,
//! décision, recettes, restitution) ne dépend d'aucun accès système.
//!
//! La règle était écrite comme une intention depuis la première session ; elle
//! est désormais **une obligation**, gardée par `s37_coeur_portable`.

/// Empreinte du contenu des gabarits embarqués (`templates/`, `socle/`),
/// calculée par `build.rs`. Deux binaires qui l'affichent identique écrivent
/// les mêmes fichiers dans un projet.
pub const EMPREINTE_GABARITS: &str = env!("SOLO_EMPREINTE_GABARITS");

pub mod alias;
pub mod appareil;
pub mod commande_attente;
pub mod anomalie;
pub mod asset;
pub mod budget;
pub mod canal;
pub mod carte;
pub mod composition;
pub mod concept;
pub mod contexte;
pub mod contexte_global;
pub mod contexte_local;
pub mod db;
pub mod declencheur;
pub mod densite;
pub mod deport;
pub mod distance;
pub mod divergence;
pub mod elagage;
pub mod error;
pub mod extraction;
pub mod fournisseur;
pub mod fraicheur;
pub mod graphe;
pub mod groupe;
pub mod horloge;
pub mod identite;
pub mod impact;
pub mod instantane;
pub mod invite;
pub mod journal;
pub mod magasin;
pub mod memoire;
pub mod mesure;
pub mod motif;
pub mod observation;
pub mod operation;
pub mod orchestrateur;
pub mod personas;
pub mod projects;
pub mod prompt;
pub mod proposition;
pub mod provenance;
pub mod quota;
pub mod recette;
pub mod registre;
pub mod reprise;
pub mod resolution;
pub mod restitution;
pub mod selection;
pub mod socle;
pub mod socle_presentation;
pub mod sollicitation;
pub mod squelette;
pub mod sujet;
pub mod usage;
pub mod verbe;
pub mod vue;

// Le coffre-fort lit le keyring du système : il ne franchit pas la frontière du
// cœur portable (`archi-coeur-portable`).
#[cfg(feature = "systeme-natif")]
pub mod vault;

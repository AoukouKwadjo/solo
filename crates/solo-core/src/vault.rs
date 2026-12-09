//! Module 1 — Vault.
//!
//! Chiffrement et stockage des credentials. Ne connaît ni l'UI, ni le serveur
//! API, ni Claude. Interface publique : `definir/obtenir/lister/supprimer_secret`.
//! La valeur déchiffrée ne transite jamais en clair sur disque ni dans les logs
//! (cf. .claude/rules/security.md) : en base, seul le ciphertext AES-256-GCM est
//! stocké ; la clé maître vit dans le keyring OS.
//!
//! v1 : clé maître aléatoire (256 bits) dans le keyring OS. Le déverrouillage par
//! mot de passe utilisateur (Argon2id) reste à ajouter (couche UX).
//!
//! Dette connue : `crypto::cle_maitre()` lit le keyring, donc un accès système,
//! interdit à terme dans le cœur. Il sortira derrière une source de clé injectée
//! (`archi-coeur-portable`) — le déploiement en ligne n'a d'ailleurs pas de
//! coffre-fort du tout.

pub mod model;
// `service` est appelé par le Context Engine (ingestion) via son interface
// publique (definir_secret) — cf. .claude/rules/architecture.md.
pub mod service;
// Un secret chiffré pour la machine par un appareil (téléphone).
pub mod sceau;
// Un secret scellé pour un appareil qui veut le **lire** (téléphone).
pub mod lecture;

mod crypto;

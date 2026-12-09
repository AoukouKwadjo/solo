//! `solo-agent` — le service qui détient les données de Solo.
//!
//! Il ouvre la base, sert le contrat de commandes, et porte ce qui touche à la
//! machine (le runner, et le coffre-fort via le cœur). La fenêtre n'est plus
//! qu'un de ses clients : c'est ce qui permet de la fermer sans rien
//! interrompre, et à un navigateur de faire le même travail.
//!
//! Le cœur (`solo-core`) est ré-exporté pour que les modules d'ici gardent les
//! chemins `crate::db` / `crate::error`.

pub use solo_core::{db, error};

pub mod assets;
pub mod build;
pub mod capacites;
pub mod disque;
pub mod emplacement;
pub mod http;
pub mod instantane;
pub mod interface;
pub mod ipc;
pub mod jeton;
pub mod lecture;
pub mod personas;
pub mod relais;
pub mod reseau;
pub mod execution;
pub mod runner;

use std::net::SocketAddr;

/// L'empreinte de **ce** binaire : la liste des commandes du contrat et le
/// contenu des gabarits qu'il écrit dans les projets.
///
/// La fenêtre la compare à celle de l'agent qui écoute déjà. Sans ce contrôle,
/// un agent détaché lancé avant une recompilation continuait de servir l'ancien
/// contrat : « commande inconnue » côté interface, anciens gabarits au
/// `solo-init`. Deux binaires compilés depuis les mêmes sources donnent la
/// même valeur, quel que soit l'ordre de compilation.
pub fn empreinte() -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut ajouter = |octets: &[u8]| {
        for &o in octets {
            hash ^= u64::from(o);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    ajouter(env!("CARGO_PKG_VERSION").as_bytes());
    for commande in ipc::COMMANDES {
        ajouter(commande.as_bytes());
        ajouter(&[0]);
    }
    ajouter(solo_core::EMPREINTE_GABARITS.as_bytes());
    format!("{hash:016x}")
}

/// Démarre l'agent de machine : base du dossier de données, jeton local, écoute
/// sur la boucle locale uniquement.
pub async fn demarrer() -> anyhow::Result<()> {
    let dossier = emplacement::dossier_donnees()?;
    let base = dossier.join("solo.db");
    let pool = db::connect(&base).await?;
    let jeton = jeton::charger_ou_creer(&dossier)?;

    // Socle déclaratif embarqué (`archi-portee-cascade`) : idempotent, donc
    // appliqué à chaque démarrage sans avoir à savoir si c'est le premier.
    // Sans lui, l'écran Décision serait correct et vide.
    let socle = solo_core::socle::amorcer(&pool).await?;
    println!(
        "socle : {} concepts · {} recettes · {} voies",
        socle.concepts, socle.recettes, socle.fournisseurs
    );

    // Socle de **présentation** (`intra-socle-presentation`), idempotent lui
    // aussi. Sans lui, un projet neuf aurait un squelette parfaitement correct
    // et vide — exactement ce que l'écran Décision avait coûté à réparer.
    let presentation = solo_core::socle_presentation::amorcer(&pool).await?;
    println!(
        "présentation : {} modules · {} pages · {} sujets · {} vues",
        presentation.modules, presentation.pages, presentation.sujets, presentation.vues
    );

    println!("base : {}", base.display());
    // SECURITY: on ne logue jamais le jeton lui-même, seulement où il se trouve.
    println!("jeton : {}", jeton::chemin(&dossier).display());

    let capacites = capacites::courantes();
    println!("déploiement : {:?}", capacites.deploiement);

    let etat = http::Etat {
        db: pool,
        jeton: std::sync::Arc::new(jeton),
        capacites,
    };
    let interface = interface::dossier_interface();

    // La porte réseau (Tailscale) : ouverte seulement s'il y a des appareils
    // jumelés, tenue à jour par son veilleur (`reseau.rs`). Un agent en ligne
    // n'a pas d'appareil à servir : il n'ouvre aucune seconde écoute.
    if etat.capacites.deploiement == capacites::Deploiement::Machine {
        tokio::spawn(reseau::veiller(etat.clone(), interface.clone()));
    }

    // SECURITY: 127.0.0.1 en dur — pas de configuration qui puisse l'exposer par
    // inadvertance (security.md 4). Le déploiement en ligne, quand il viendra,
    // sera un point d'entrée distinct, sans runner ni coffre-fort.
    let adresse = SocketAddr::from(([127, 0, 0, 1], http::PORT));
    http::servir(adresse, etat, interface).await
}

//! Ce dont **ce** déploiement est capable.
//!
//! Tâche d'idéation `archi-capacites`. Le service annonce ; le client décide.
//! Sans cette annonce, le client suppose puis échoue — un bouton qui ouvre un
//! sélecteur de fichiers natif n'a aucun sens dans un onglet de navigateur, et
//! aucun sens du tout si l'agent est hébergé en ligne.
//!
//! Le même binaire sera déployé deux fois : sur la machine (runner, coffre-fort
//! et disque) et en ligne (aucun des trois). C'est ce qui rend l'hébergement
//! acceptable — le serveur ne peut rien exécuter chez personne — et c'est
//! exactement ce que ce module rend **observable par le client**.

use serde::Serialize;

/// Où tourne cet agent, du point de vue de ce qu'il a le droit de faire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Deploiement {
    /// Sur la machine du développeur : tout est permis.
    Machine,
    /// Sur un serveur loué : ni runner, ni coffre-fort, ni disque local.
    EnLigne,
    /// Un appareil jumelé (téléphone) qui joint l'agent de la machine par le
    /// réseau privé : il consulte et répond, il n'agit pas sur la machine.
    Appareil,
}

/// L'annonce faite au client.
#[derive(Debug, Clone, Serialize)]
pub struct Capacites {
    pub deploiement: Deploiement,
    /// Exécuter une commande sur la machine.
    pub runner: bool,
    /// Lire et écrire des secrets déchiffrés.
    pub coffre: bool,
    /// Parcourir l'arborescence de fichiers de la machine.
    pub disque: bool,
}

impl Capacites {
    /// Agent de machine : tout est disponible.
    pub fn machine() -> Self {
        Self {
            deploiement: Deploiement::Machine,
            runner: true,
            coffre: true,
            disque: true,
        }
    }

    /// Agent en ligne : il sert la connaissance, rien d'autre.
    ///
    // SECURITY: c'est ici que se tient la promesse « le serveur ne peut rien
    // exécuter chez personne ». Les trois capacités sensibles y sont fausses.
    pub fn en_ligne() -> Self {
        Self {
            deploiement: Deploiement::EnLigne,
            runner: false,
            coffre: false,
            disque: false,
        }
    }

    /// Ce qu'un appareil jumelé peut demander à l'agent de la machine.
    ///
    // SECURITY: le même retrait que le profil en ligne, appliqué **par requête**
    // à tout ce qui arrive avec un jeton d'appareil. Le masquage du client web
    // n'était que de l'affichage ; c'est ici qu'il devient une barrière : un
    // téléphone volé, jeton compris, ne lance rien, ne lit aucun secret, ne
    // parcourt pas le disque.
    pub fn appareil() -> Self {
        Self {
            deploiement: Deploiement::Appareil,
            runner: false,
            coffre: false,
            disque: false,
        }
    }
}

impl Capacites {
    /// Cette capacité **nommée par un verbe** est-elle disponible ici ?
    ///
    /// Le cœur nomme (`crate::verbe`), l'agent tranche. C'est ce partage qui
    /// permet au vocabulaire de rester **global** — un seul jeu de verbes,
    /// partout — pendant que la disponibilité, elle, varie d'un déploiement à
    /// l'autre. Un registre par plateforme aurait fragmenté le vocabulaire.
    pub fn couvre(&self, capacite: Option<&str>) -> bool {
        match capacite {
            None => true,
            Some(solo_core::verbe::RUNNER) => self.runner,
            Some(solo_core::verbe::COFFRE) => self.coffre,
            Some(solo_core::verbe::DISQUE) => self.disque,
            // Une capacité que cet agent ne connaît pas est traitée comme
            // absente : mieux vaut masquer un verbe que promettre à tort.
            Some(_) => false,
        }
    }
}

/// Un verbe et sa disponibilité **ici**.
#[derive(Debug, Clone, Serialize)]
pub struct VerbeDisponible {
    #[serde(flatten)]
    pub verbe: solo_core::verbe::Verbe,
    pub disponible: bool,
}

/// Le vocabulaire complet, annoté de ce que ce déploiement sait faire.
pub fn verbes(capacites: &Capacites) -> Vec<VerbeDisponible> {
    solo_core::verbe::tous()
        .iter()
        .map(|verbe| VerbeDisponible {
            verbe: *verbe,
            disponible: capacites.couvre(verbe.capacite),
        })
        .collect()
}

/// Capacités de l'agent courant.
///
/// `SOLO_DEPLOIEMENT=en-ligne` bascule le profil : le déploiement en ligne
/// n'existe pas encore, mais le client doit pouvoir être éprouvé contre lui dès
/// maintenant, sinon on ne découvrira ses hypothèses qu'une fois hébergé.
pub fn courantes() -> Capacites {
    match std::env::var("SOLO_DEPLOIEMENT").as_deref() {
        Ok("en-ligne") => Capacites::en_ligne(),
        _ => Capacites::machine(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_deploiement_en_ligne_ne_peut_rien_faire_sur_une_machine() {
        let c = Capacites::en_ligne();
        assert!(!c.runner, "un serveur ne doit rien exécuter chez personne");
        assert!(!c.coffre, "les secrets ne quittent jamais la machine");
        assert!(!c.disque);
    }

    #[test]
    fn le_profil_se_serialise_en_kebab() {
        let json = serde_json::to_value(Capacites::en_ligne()).unwrap();
        assert_eq!(json["deploiement"], "en-ligne");
    }
}

//! Test de session **S18**, côté agent — `archi-registre-verbes`.
//!
//! « Le registre est **global** — un seul vocabulaire, partout. Leur
//! **disponibilité** ne l'est pas : lancer une commande n'existe pas dans un
//! navigateur, ni sur une montre. C'est la déclaration de capacités qui le dit,
//! pas un registre par plateforme, sinon le vocabulaire se fragmenterait. »
//!
//! C'est la jonction entre S4 (les capacités annoncées) et S18 (le vocabulaire
//! fermé) : le cœur **nomme** la capacité qu'un verbe exige, l'agent **tranche**.

use solo_agent::capacites::{verbes, Capacites};

/// Le vocabulaire est identique dans les deux déploiements — c'est ce que veut
/// dire « global ». Seule la colonne `disponible` change.
#[test]
fn le_vocabulaire_est_le_meme_partout() {
    let sur_machine = verbes(&Capacites::machine());
    let en_ligne = verbes(&Capacites::en_ligne());

    assert_eq!(sur_machine.len(), en_ligne.len());
    let codes = |v: &[solo_agent::capacites::VerbeDisponible]| -> Vec<String> {
        v.iter().map(|x| x.verbe.code.to_string()).collect()
    };
    assert_eq!(codes(&sur_machine), codes(&en_ligne));
}

/// Sur la machine, tout est faisable.
#[test]
fn sur_la_machine_tous_les_verbes_sont_disponibles() {
    assert!(verbes(&Capacites::machine()).iter().all(|v| v.disponible));
}

/// En ligne, ce qui touche à une machine disparaît — et ce qui n'y touche pas
/// reste. Sans cette seconde moitié, l'agent en ligne serait inutile.
#[test]
fn en_ligne_seuls_les_verbes_sans_capacite_restent() {
    let en_ligne = verbes(&Capacites::en_ligne());
    let dispo = |code: &str| {
        en_ligne
            .iter()
            .find(|v| v.verbe.code == code)
            .unwrap()
            .disponible
    };

    // SECURITY: la promesse de S4 — « le serveur ne peut rien exécuter chez
    // personne » — doit tenir jusque dans le vocabulaire.
    assert!(!dispo("lancer-commande"));
    assert!(!dispo("lancer-detache"));
    assert!(!dispo("creer-dossier"));
    assert!(!dispo("lire-secret"));
    assert!(!dispo("ingerer-projet"));

    // …mais la connaissance, elle, circule.
    assert!(dispo("noter-valeur"));
    assert!(dispo("ingerer-element"));
}

/// Une capacité que l'agent ne connaît pas est traitée comme **absente** :
/// mieux vaut masquer un verbe que promettre à tort.
#[test]
fn une_capacite_inconnue_vaut_indisponible() {
    assert!(!Capacites::machine().couvre(Some("telepathie")));
    assert!(Capacites::en_ligne().couvre(None));
}

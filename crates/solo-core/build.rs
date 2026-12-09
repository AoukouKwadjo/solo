//! Empreinte des gabarits embarqués.
//!
//! `include_dir!` copie `templates/` et `socle/` dans le binaire, mais sur Rust
//! stable il ne déclare pas ces fichiers à Cargo : modifier un gabarit sans
//! toucher au Rust laissait l'ancien contenu embarqué. C'est ainsi qu'un
//! `solo-init` a pu écrire 13 commandes quand le dépôt en comptait 21.
//!
//! Ce script répare les deux bouts : il demande à Cargo de le relancer dès qu'un
//! gabarit change, et il publie une empreinte de leur contenu. Comme la valeur
//! de `SOLO_EMPREINTE_GABARITS` change, le crate est forcément recompilé — et
//! l'agent s'en sert pour dire à la fenêtre de quelle version il est.

use std::fs;
use std::path::Path;

const DOSSIERS: &[&str] = &["templates", "socle"];

/// FNV-1a 64 bits : stable d'une compilation à l'autre, sans dépendance.
fn fnv(hash: &mut u64, octets: &[u8]) {
    for &o in octets {
        *hash ^= u64::from(o);
        *hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
}

fn parcourir(dossier: &Path, racine: &Path, hash: &mut u64) {
    let Ok(lecture) = fs::read_dir(dossier) else { return };
    let mut entrees: Vec<_> = lecture.filter_map(Result::ok).map(|e| e.path()).collect();
    // L'ordre de `read_dir` dépend du système : on trie pour une empreinte stable.
    entrees.sort();
    for chemin in entrees {
        if chemin.is_dir() {
            parcourir(&chemin, racine, hash);
        } else if let Ok(contenu) = fs::read(&chemin) {
            let relatif = chemin.strip_prefix(racine).unwrap_or(&chemin);
            fnv(hash, relatif.to_string_lossy().replace('\\', "/").as_bytes());
            fnv(hash, &[0]);
            fnv(hash, &contenu);
        }
    }
}

fn main() {
    let racine = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for dossier in DOSSIERS {
        // Cargo surveille un dossier récursivement : tout ajout, retrait ou
        // modification de gabarit relance ce script.
        println!("cargo:rerun-if-changed={dossier}");
        parcourir(&racine.join(dossier), racine, &mut hash);
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-env=SOLO_EMPREINTE_GABARITS={hash:016x}");
}

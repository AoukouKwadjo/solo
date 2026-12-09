//! Test de session **S37** — phase D, tâche `archi-coeur-portable`.
//!
//! « Interdire au cœur tout accès direct au système — fichiers, processus,
//! horloge, réseau, gestionnaire de secrets. Tout passe par un contrat dont
//! l'implémentation vit à l'extérieur. […] **La règle était déjà écrite comme
//! une intention ; elle devient une obligation.** »
//!
//! Une intention se relit ; une obligation se vérifie. La frontière est ici une
//! **porte de compilation** — la feature `systeme-natif`, activée par défaut :
//!
//! ```text
//! cargo check -p solo-core --no-default-features   # le cœur, sans le système
//! ```
//!
//! Ce fichier garde les deux moitiés de cette phrase :
//! 1. la porte **existe** et la seule dépendance système est derrière elle ;
//! 2. **rien** n'accède au système hors de la porte — sinon la commande
//!    ci-dessus cesserait de compiler, et personne ne s'en apercevrait avant
//!    d'essayer de viser le navigateur.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Ce qui, dans du code, **touche la machine**. Des identifiants, jamais des
/// mots : `fichier` est un nom de variable légitime, `std::fs` ne l'est pas.
const ACCES_SYSTEME: &[&str] = &[
    "std::fs",
    "std::process::",
    "std::net::",
    "std::env::",
    "keyring::",
    "SystemTime::now",
    "Instant::now",
];

/// **L'unique exception**, et elle est documentée dans le fichier lui-même.
///
/// Ouvrir la base est l'affaire du *magasin*, pas de la logique : le cœur ne
/// nomme aucun emplacement, l'appelant passe le chemin. C'est ce fichier — et
/// lui seul — qui aura une seconde implémentation le jour du magasin de
/// navigateur (SQLite-WASM sur OPFS).
///
/// Une exception de plus doit se décider **ici**, en modifiant ce test.
const EXCEPTIONS: &[&str] = &["db.rs"];

fn racine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn fichiers_rust(dir: &Path, sortie: &mut Vec<PathBuf>) {
    for entree in std::fs::read_dir(dir).unwrap() {
        let chemin = entree.unwrap().path();
        if chemin.is_dir() {
            fichiers_rust(&chemin, sortie);
        } else if chemin.extension().is_some_and(|e| e == "rs") {
            sortie.push(chemin);
        }
    }
}

/// Le code **de production** d'un fichier : sans les commentaires (un `//
/// std::fs` n'est pas un accès) et sans le module de tests de fin de fichier
/// (un test a le droit d'écrire dans `temp_dir`, il ne tourne pas dans un
/// navigateur).
fn production(source: &str) -> String {
    let corps = source
        .split_once("\n#[cfg(test)]")
        .map(|(avant, _)| avant)
        .unwrap_or(source);
    let corps = corps
        .split_once("\n#[cfg(any(test,")
        .map(|(avant, _)| avant)
        .unwrap_or(corps);
    corps
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            !t.starts_with("//") && !t.starts_with("#!")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Les modules déclarés derrière la porte, lus dans les deux fichiers qui les
/// déclarent. On ne les liste pas à la main : le test doit suivre le code.
fn modules_derriere_la_porte() -> BTreeSet<String> {
    let mut noms = BTreeSet::new();
    for declarant in ["src/lib.rs", "src/projects/service.rs"] {
        let source = std::fs::read_to_string(racine().join(declarant)).unwrap();
        for morceau in source.split("#[cfg(feature = \"systeme-natif\")]").skip(1) {
            // Ce qui suit immédiatement l'attribut : `mod x;`, `pub mod x;`,
            // `pub use x::…`. Seule la déclaration de module nous intéresse.
            let ligne = morceau.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            let ligne = ligne.trim().trim_start_matches("pub ");
            if let Some(reste) = ligne.strip_prefix("mod ") {
                noms.insert(reste.trim_end_matches(';').trim().to_string());
            }
        }
    }
    noms
}

// ── 1. La porte existe, et la dépendance système est derrière ───────────────

#[test]
fn la_porte_de_compilation_existe_et_est_ouverte_par_defaut() {
    let manifeste = std::fs::read_to_string(racine().join("Cargo.toml")).unwrap();

    assert!(
        manifeste.contains("default = [\"systeme-natif\"]"),
        "la porte doit être ouverte par défaut : un build normal ne change pas"
    );
    assert!(
        manifeste.contains("systeme-natif = [\"dep:keyring\"]"),
        "la feature doit entraîner la seule dépendance système"
    );
    // Optionnelle : sans la porte, le keyring n'est même pas compilé. Une
    // dépendance obligatoire aurait laissé le cœur lié au système même une fois
    // le code retiré.
    assert!(
        manifeste.contains("keyring = { workspace = true, optional = true }"),
        "keyring doit être optionnel, sinon la frontière n'est que du code"
    );
}

#[test]
fn le_coffre_fort_et_les_adaptateurs_de_fichiers_sont_derriere_la_porte() {
    let derriere = modules_derriere_la_porte();

    for attendu in [
        "vault",              // keyring OS
        "adaptateur_fichier", // lit et écrit le `.solo/` d'un projet
        "decouverte",         // parcourt un dossier racine
        "media",              // lit un fichier image
        "scaffold",           // écrit un squelette de projet
    ] {
        assert!(
            derriere.contains(attendu),
            "« {attendu} » touche le système et doit vivre derrière `systeme-natif` \
             (derrière la porte aujourd'hui : {derriere:?})"
        );
    }
}

// ── 2. Rien d'autre ne touche le système ────────────────────────────────────

/// La garde principale. Un fichier du cœur est en règle s'il est **soit**
/// entièrement derrière la porte, **soit** sans aucun accès système, **soit**
/// gardé fonction par fichier (tout accès après un `#[cfg(feature =
/// "systeme-natif")]`), **soit** l'exception documentée.
#[test]
fn aucun_acces_systeme_hors_de_la_porte() {
    let src = racine().join("src");
    let mut fichiers = Vec::new();
    fichiers_rust(&src, &mut fichiers);
    assert!(fichiers.len() > 30, "le cœur a plus de 30 fichiers");

    let derriere = modules_derriere_la_porte();
    let mut fautifs: Vec<String> = Vec::new();
    let mut examines = 0usize;

    for fichier in &fichiers {
        let relatif = fichier.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");

        // Un module derrière la porte, et tout ce qu'il contient.
        let racine_module = relatif.split('/').next().unwrap_or("");
        let dernier = relatif.rsplit('/').next().unwrap_or("");
        if derriere.contains(racine_module)
            || derriere.contains(dernier.trim_end_matches(".rs"))
            || relatif
                .split('/')
                .any(|s| derriere.contains(s.trim_end_matches(".rs")))
        {
            continue;
        }
        if EXCEPTIONS.contains(&relatif.as_str()) || EXCEPTIONS.contains(&dernier) {
            continue;
        }

        examines += 1;
        let source = std::fs::read_to_string(fichier).unwrap();
        let corps = production(&source);

        // Ce qui suit le premier verrou de fichier est, par construction, gardé.
        let libre = corps
            .split_once("#[cfg(feature = \"systeme-natif\")]")
            .map(|(avant, _)| avant.to_string())
            .unwrap_or(corps);

        for acces in ACCES_SYSTEME {
            if libre.contains(acces) {
                fautifs.push(format!("{relatif} → {acces}"));
            }
        }
    }

    assert!(examines >= 25, "trop peu de fichiers réellement examinés");
    assert!(
        fautifs.is_empty(),
        "le cœur portable touche le système hors de la porte `systeme-natif` :\n  {}\n\
         → soit le module passe derrière la porte, soit l'accès passe par un contrat \
         (magasin), soit l'exception se décide dans EXCEPTIONS de ce test.",
        fautifs.join("\n  ")
    );
}

/// Le gestionnaire de secrets est le cas le plus grave — un cœur qui l'appelle
/// ne tournera **jamais** dans un navigateur. On le vérifie séparément, sur le
/// crate entier, sans exception possible.
#[test]
fn le_gestionnaire_de_secrets_n_est_nomme_que_dans_le_coffre_fort() {
    let src = racine().join("src");
    let mut fichiers = Vec::new();
    fichiers_rust(&src, &mut fichiers);

    for fichier in &fichiers {
        let relatif = fichier.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        if relatif.starts_with("vault/") {
            continue;
        }
        let corps = production(&std::fs::read_to_string(fichier).unwrap());
        assert!(
            !corps.contains("keyring::"),
            "{relatif} appelle le keyring : seul `vault/` le peut, et il est derrière la porte"
        );
    }
}

// ── 3. Ce que la frontière laisse passer ────────────────────────────────────

/// La contrepartie du test précédent : la frontière ne doit pas être un mur.
/// Tout ce qui **décide** — vocabulaire, recettes, voies, verbes, restitution —
/// reste du bon côté, et c'est ce qui rend la porte utile plutôt que cosmétique.
#[test]
fn la_logique_de_decision_reste_du_cote_portable() {
    let source = std::fs::read_to_string(racine().join("src/lib.rs")).unwrap();
    let portable = source
        .split_once("#[cfg(feature = \"systeme-natif\")]")
        .map(|(avant, _)| avant.to_string())
        .unwrap_or(source);

    for module in [
        "pub mod concept;",
        "pub mod recette;",
        "pub mod fournisseur;",
        "pub mod verbe;",
        "pub mod sollicitation;",
        "pub mod composition;",
        "pub mod restitution;",
        "pub mod contexte;",
        "pub mod magasin;",
        "pub mod identite;",
    ] {
        assert!(
            portable.contains(module),
            "« {module} » doit rester déclaré **avant** la porte : la décision est \
             portable, sinon la frontière n'aurait aucun intérêt"
        );
    }
}

/// Le cœur ne doit nommer **aucun emplacement** du système : pas de
/// `AppData`, pas de `/home`, pas de nom de dossier de données. C'est la règle
/// qui rendait déjà `db::connect` acceptable — l'appelant décide où.
#[test]
fn le_coeur_ne_nomme_aucun_emplacement_systeme() {
    let src = racine().join("src");
    let mut fichiers = Vec::new();
    fichiers_rust(&src, &mut fichiers);

    for fichier in &fichiers {
        let relatif = fichier.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        let corps = production(&std::fs::read_to_string(fichier).unwrap());
        for emplacement in ["AppData", "app_data_dir", "Library/Application", "$HOME"] {
            assert!(
                !corps.contains(emplacement),
                "{relatif} nomme « {emplacement} » : le cœur reçoit ses chemins, il ne les invente pas"
            );
        }
    }
}

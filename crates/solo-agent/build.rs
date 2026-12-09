//! Un manifeste d'application embarqué dans `solo-agent.exe`, sous Windows.
//!
//! L'icône du serveur (`plateau`) passe par `muda`. Compilée avec la fenêtre,
//! qui active sa feature `common-controls-v6` (Cargo unifie les features dans
//! le workspace), elle importe des fonctions des contrôles communs **v6**, que
//! Windows ne charge que si le programme le déclare dans son manifeste. Sans
//! lui, l'agent ne démarrait même pas (point d'entrée introuvable), et la
//! fenêtre attendait cinq secondes pour rien. La fenêtre a ce manifeste par
//! `tauri-build` ; l'agent le demande ici à l'éditeur de liens, sans crate.

fn main() {
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if windows && msvc {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
    println!("cargo:rerun-if-changed=build.rs");
}

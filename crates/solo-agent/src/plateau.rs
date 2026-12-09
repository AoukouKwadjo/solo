//! L'icône du serveur dans la barre des tâches, façon Laragon : le serveur
//! tourne sans l'interface, et se pilote d'un menu — ouvrir Solo, ouvrir dans
//! le navigateur, voir s'il écoute et si la porte du téléphone est ouverte,
//! démarrer avec Windows, s'arrêter.
//!
//! La boucle de messages tient le fil principal (Windows l'exige pour une
//! icône) ; le serveur tourne sur un autre fil, dans son propre runtime. S'il
//! s'arrête — un autre agent écoute déjà, par exemple — l'icône part avec lui.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

enum Signal {
    Menu(MenuEvent),
    Arrete(String),
}

const ICONE: &[u8] = include_bytes!("../../../src-tauri/icons/32x32.png");
const ADRESSE: &str = "http://127.0.0.1:47821/?bureau";

fn icone() -> anyhow::Result<Icon> {
    let mut lecteur = png::Decoder::new(ICONE);
    lecteur.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut image = lecteur.read_info()?;
    let mut octets = vec![0; image.output_buffer_size()];
    let info = image.next_frame(&mut octets)?;
    octets.truncate(info.buffer_size());
    Ok(Icon::from_rgba(octets, info.width, info.height)?)
}

/// La fenêtre de Solo, à côté de l'agent (installée ou compilée).
fn fenetre() -> Option<PathBuf> {
    let nom = if cfg!(windows) { "solo.exe" } else { "solo" };
    let chemin = std::env::current_exe().ok()?.parent()?.join(nom);
    chemin.exists().then_some(chemin)
}

fn ouvrir_navigateur() {
    if let Err(e) = solo_agent::runner::service::ouvrir(ADRESSE) {
        eprintln!("plateau : navigateur ({e})");
    }
}

/// La fenêtre si elle est là, sinon le navigateur : « Ouvrir Solo » mène
/// toujours quelque part.
fn ouvrir_solo() {
    match fenetre() {
        Some(f) => {
            if let Err(e) = std::process::Command::new(&f).spawn() {
                eprintln!("plateau : {} ({e})", f.display());
                ouvrir_navigateur();
            }
        }
        None => ouvrir_navigateur(),
    }
}

fn libelle_porte() -> String {
    match solo_agent::reseau::porte_ouverte() {
        Some(a) => format!("Téléphone : porte ouverte ({})", a.ip()),
        None => "Téléphone : porte fermée (aucun appareil jumelé, ou Tailscale absent)".into(),
    }
}

/// Démarre le serveur sous son icône. Ne rend pas la main.
pub fn lancer() -> anyhow::Result<()> {
    let boucle = EventLoopBuilder::<Signal>::with_user_event().build();

    let proxy = boucle.create_proxy();
    std::thread::spawn(move || {
        let fin = tokio::runtime::Runtime::new()
            .map_err(anyhow::Error::from)
            .and_then(|rt| rt.block_on(solo_agent::demarrer()));
        let raison = match fin {
            Ok(()) => "le serveur s'est arrêté".to_string(),
            Err(e) => format!("{e:#}"),
        };
        let _ = proxy.send_event(Signal::Arrete(raison));
    });
    let proxy = boucle.create_proxy();
    MenuEvent::set_event_handler(Some(move |e| {
        let _ = proxy.send_event(Signal::Menu(e));
    }));

    let ouvrir = MenuItem::new("Ouvrir Solo", true, None);
    let navigateur = MenuItem::new("Ouvrir dans le navigateur", true, None);
    let serveur = MenuItem::new("Serveur : à l'écoute sur 127.0.0.1:47821", false, None);
    let porte = MenuItem::new(libelle_porte(), false, None);
    let avec_windows = CheckMenuItem::new("Démarrer avec Windows", demarrage::possible(), demarrage::actif(), None);
    let arreter = MenuItem::new("Arrêter le serveur", true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &ouvrir,
        &navigateur,
        &PredefinedMenuItem::separator(),
        &serveur,
        &porte,
        &PredefinedMenuItem::separator(),
        &avec_windows,
        &PredefinedMenuItem::separator(),
        &arreter,
    ])?;
    let image = icone()?;

    let mut tenue: Option<TrayIcon> = None;
    let mut menu = Some(menu);
    boucle.run(move |evenement, _, flux| {
        *flux = ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(5));
        match evenement {
            Event::NewEvents(StartCause::Init) => {
                let Some(menu) = menu.take() else { return };
                match TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("Solo — serveur")
                    .with_icon(image.clone())
                    .build()
                {
                    Ok(t) => tenue = Some(t),
                    // Pas d'icône (session sans bureau) : le serveur tourne quand même.
                    Err(e) => eprintln!("plateau : icône impossible ({e})"),
                }
            }
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                porte.set_text(libelle_porte());
            }
            Event::UserEvent(Signal::Menu(e)) => {
                if e.id == ouvrir.id() {
                    ouvrir_solo();
                } else if e.id == navigateur.id() {
                    ouvrir_navigateur();
                } else if e.id == avec_windows.id() {
                    let voulu = avec_windows.is_checked();
                    if let Err(err) = demarrage::regler(voulu) {
                        eprintln!("plateau : démarrage avec Windows ({err})");
                    }
                    avec_windows.set_checked(demarrage::actif());
                } else if e.id == arreter.id() {
                    tenue.take();
                    *flux = ControlFlow::ExitWithCode(0);
                }
            }
            Event::UserEvent(Signal::Arrete(raison)) => {
                eprintln!("{raison}");
                tenue.take();
                *flux = ControlFlow::ExitWithCode(1);
            }
            _ => {}
        }
    })
}

/// « Démarrer avec Windows » : une valeur sous la clé `Run` de l'utilisateur,
/// qui lance **ce** binaire — le serveur seul, sans l'interface. Éteint tant
/// que la personne ne l'a pas coché.
#[cfg(windows)]
mod demarrage {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const CLE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NOM: &str = "Solo (serveur)";

    pub fn possible() -> bool {
        true
    }

    pub fn actif() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(CLE)
            .and_then(|k| k.get_value::<String, _>(NOM))
            .is_ok()
    }

    pub fn regler(oui: bool) -> std::io::Result<()> {
        let (cle, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(CLE)?;
        if oui {
            let exe = std::env::current_exe()?;
            cle.set_value(NOM, &format!("\"{}\"", exe.display()))
        } else {
            match cle.delete_value(NOM) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                r => r,
            }
        }
    }
}

#[cfg(not(windows))]
mod demarrage {
    pub fn possible() -> bool {
        false
    }
    pub fn actif() -> bool {
        false
    }
    pub fn regler(_: bool) -> std::io::Result<()> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "seulement sous Windows pour l'instant"))
    }
}

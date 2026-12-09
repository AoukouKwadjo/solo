//! La porte réseau de l'agent : l'écoute sur l'adresse Tailscale, pour les
//! appareils jumelés.
//!
//! ## Ouverte seulement quand elle sert
//!
//! L'écoute de `127.0.0.1` ne bouge pas. La seconde, sur l'adresse Tailscale de
//! la machine, n'existe que s'il reste **au moins un appareil jumelé non
//! révoqué** : rien n'écoute sur le réseau sans raison. Un veilleur la tient à
//! jour — au démarrage, à chaque jumelage ou révocation ([`reveiller`]), et
//! toutes les 30 s (Tailscale peut démarrer après l'agent, ou changer
//! d'adresse).
//!
// SECURITY: jamais `0.0.0.0` (security.md §4) : on n'écoute que sur une adresse
// de la plage Tailscale (100.64.0.0/10), lue auprès de Tailscale lui-même. Et ce
// que sert cette porte est décidé par `http::routeur_reseau` : ni `/contexte`
// (le jeton maître ne sort pas de la machine), ni jeton maître accepté.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, UNIX_EPOCH};

use tokio::sync::{oneshot, Notify};

use crate::http;

/// Le signal « réévalue la porte maintenant » (jumelage, révocation).
fn reveil() -> &'static Notify {
    static REVEIL: OnceLock<Notify> = OnceLock::new();
    REVEIL.get_or_init(Notify::new)
}

/// Demande au veilleur de réévaluer la porte sans attendre son prochain tour.
pub fn reveiller() {
    reveil().notify_one();
}

/// Une adresse de la plage que Tailscale attribue (CGNAT, 100.64.0.0/10).
fn est_tailscale(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

/// L'adresse Tailscale de cette machine, si Tailscale tourne.
///
/// Lue auprès de la CLI de Tailscale (`tailscale ip -4`) plutôt qu'en devinant
/// parmi les interfaces : une autre interface peut porter une adresse de la
/// même plage (un autre VPN), et c'est l'adresse **de Tailscale** qu'on veut.
pub fn adresse_tailscale() -> Option<Ipv4Addr> {
    let candidats: &[&str] = if cfg!(windows) {
        &["tailscale", r"C:\Program Files\Tailscale\tailscale.exe"]
    } else {
        &["tailscale", "/usr/bin/tailscale", "/Applications/Tailscale.app/Contents/MacOS/Tailscale"]
    };
    for programme in candidats {
        let mut commande = std::process::Command::new(programme);
        commande.args(["ip", "-4"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW : l'agent est détaché, pas de console qui clignote.
            commande.creation_flags(0x0800_0000);
        }
        let Ok(sortie) = commande.output() else { continue };
        if !sortie.status.success() {
            continue;
        }
        let texte = String::from_utf8_lossy(&sortie.stdout);
        if let Some(ip) = texte
            .lines()
            .filter_map(|l| l.trim().parse::<Ipv4Addr>().ok())
            .find(|ip| est_tailscale(*ip))
        {
            return Some(ip);
        }
    }
    None
}

/// L'adresse que le QR code d'un jumelage fait ouvrir au téléphone.
pub fn adresse_jumelage(ip: Ipv4Addr, jeton: &str) -> String {
    format!("http://{ip}:{}/mobile.html#jumelage={jeton}", http::PORT)
}

/// Où la porte réseau sert l'app Android : `http://<ip>:47821/solo.apk`.
pub const ROUTE_APK: &str = "/solo.apk";

/// L'adresse de l'APK, marquée par sa construction (`?v=<date du fichier>`) :
/// une nouvelle construction est une nouvelle adresse, qu'aucun téléchargement
/// commencé sur l'ancienne ne peut reprendre.
fn route_apk_versionnee(modifie: Option<u64>) -> String {
    match modifie {
        Some(v) => format!("{ROUTE_APK}?v={v}"),
        None => ROUTE_APK.to_string(),
    }
}

fn date_apk(meta: &std::fs::Metadata) -> Option<u64> {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

/// Le fichier de l'app Android que « Mes appareils » propose au téléphone.
/// `npm run mobile:apk` le dépose dans le dossier de données, à côté de la base.
pub fn chemin_apk() -> Option<PathBuf> {
    crate::emplacement::dossier_donnees()
        .ok()
        .map(|d| d.join("mobile").join("solo.apk"))
}

/// Ce que « Mes appareils » montre de l'APK, s'il a été construit : son
/// adresse de téléchargement (si Tailscale tourne), sa taille, sa date.
pub fn apk_disponible(ip: Option<Ipv4Addr>) -> Option<serde_json::Value> {
    let meta = std::fs::metadata(chemin_apk()?).ok()?;
    let modifie = date_apk(&meta);
    let route = route_apk_versionnee(modifie);
    Some(serde_json::json!({
        "adresse": ip.map(|ip| format!("http://{ip}:{}{route}", http::PORT)),
        "taille": meta.len(),
        "modifie": modifie,
    }))
}

/// Ce qu'un téléphone a besoin de savoir de l'APK servi pour se mettre à jour :
/// l'identité de l'interface qu'il embarque (`solo.apk.json`, déposé par
/// `scripts/copier-apk.mjs`) et sa taille. `None` si aucun APK n'a été construit.
pub fn version_apk() -> Option<serde_json::Value> {
    let chemin = chemin_apk()?;
    let meta = std::fs::metadata(&chemin).ok()?;
    let taille = meta.len();
    let construction = std::fs::read_to_string(chemin.with_extension("apk.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("construction").and_then(|c| c.as_u64()));
    Some(serde_json::json!({
        "chemin": route_apk_versionnee(date_apk(&meta)),
        "construction": construction,
        "taille": taille,
    }))
}

fn porte_courante() -> &'static std::sync::Mutex<Option<SocketAddr>> {
    static PORTE: OnceLock<std::sync::Mutex<Option<SocketAddr>>> = OnceLock::new();
    PORTE.get_or_init(|| std::sync::Mutex::new(None))
}

/// L'adresse de la porte réseau si elle est ouverte — l'icône du serveur la
/// montre. Tenue par le veilleur, seul à l'ouvrir et à la fermer.
pub fn porte_ouverte() -> Option<SocketAddr> {
    porte_courante().lock().ok().and_then(|p| *p)
}

/// Une porte ouverte : son adresse, et de quoi la refermer.
struct Porte {
    adresse: SocketAddr,
    fermer: oneshot::Sender<()>,
}

/// Tient la porte réseau à jour, jusqu'à l'arrêt du processus.
pub async fn veiller(etat: http::Etat, interface: Option<PathBuf>) {
    let mut porte: Option<Porte> = None;
    loop {
        let voulue = match solo_core::appareil::actifs(&etat.db).await {
            Ok(n) if n > 0 => adresse_tailscale().map(|ip| SocketAddr::from((ip, http::PORT))),
            Ok(_) => None,
            Err(e) => {
                eprintln!("porte réseau : lecture des appareils impossible ({e})");
                porte.as_ref().map(|p| p.adresse)
            }
        };

        if porte.as_ref().map(|p| p.adresse) != voulue {
            if let Some(p) = porte.take() {
                let _ = p.fermer.send(());
                println!("porte réseau fermée ({})", p.adresse);
                // Les relais écoutaient sur cette adresse, pour ces appareils :
                // ils partent avec la porte.
                crate::relais::fermer_tous();
                crate::build::oublier_tous();
            }
            if let Some(adresse) = voulue {
                match tokio::net::TcpListener::bind(adresse).await {
                    Ok(ecoute) => {
                        let (fermer, ferme) = oneshot::channel::<()>();
                        let routeur = http::routeur_reseau(etat.clone(), interface.clone());
                        tokio::spawn(async move {
                            let servi = axum::serve(ecoute, routeur)
                                .with_graceful_shutdown(async {
                                    let _ = ferme.await;
                                })
                                .await;
                            if let Err(e) = servi {
                                eprintln!("porte réseau : {e}");
                            }
                        });
                        println!("porte réseau ouverte : http://{adresse} (appareils jumelés)");
                        porte = Some(Porte { adresse, fermer });
                    }
                    // Tailscale peut annoncer l'adresse un instant avant que
                    // l'interface l'accepte : on réessaiera au prochain tour.
                    Err(e) => eprintln!("porte réseau : écoute sur {adresse} impossible ({e})"),
                }
            }
        }

        if let Ok(mut p) = porte_courante().lock() {
            *p = porte.as_ref().map(|p| p.adresse);
        }

        tokio::select! {
            _ = reveil().notified() => {}
            _ = tokio::time::sleep(Duration::from_secs(30)) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seule_la_plage_tailscale_est_retenue() {
        assert!(est_tailscale(Ipv4Addr::new(100, 64, 0, 1)));
        assert!(est_tailscale(Ipv4Addr::new(100, 127, 255, 254)));
        assert!(!est_tailscale(Ipv4Addr::new(100, 128, 0, 1)));
        assert!(!est_tailscale(Ipv4Addr::new(100, 63, 0, 1)));
        assert!(!est_tailscale(Ipv4Addr::new(192, 168, 1, 10)));
        assert!(!est_tailscale(Ipv4Addr::new(0, 0, 0, 0)));
    }

    #[test]
    fn l_adresse_de_jumelage_ouvre_le_client_web() {
        let a = adresse_jumelage(Ipv4Addr::new(100, 101, 102, 103), "abc");
        assert_eq!(a, "http://100.101.102.103:47821/mobile.html#jumelage=abc");
    }
}

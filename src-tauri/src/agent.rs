//! Le lien entre la fenêtre et l'agent.
//!
//! La fenêtre n'ouvre plus la base : l'agent en est propriétaire. Elle se
//! contente de **s'assurer qu'il tourne — et qu'il est à jour**, puis de donner
//! au front son adresse et son jeton. C'est tout ce qui reste d'IPC dans ce
//! crate — et c'est volontaire : ce qui reste ici est ce qu'un navigateur ne
//! peut pas faire.
//!
//! « À jour » compte autant que « tourne » : l'agent est détaché et survit aux
//! recompilations. Un agent de septembre servait encore le contrat de septembre
//! en novembre — « commande inconnue » côté interface, anciens gabarits au
//! `solo-init`. La fenêtre compare donc son empreinte (`solo_agent::empreinte`)
//! à celle que l'agent publie sur `/sante`, et remplace un agent périmé.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;

use crate::error::AppResult;

/// Port de l'agent de machine (doit rester aligné sur `solo_agent::http::PORT`).
const PORT: u16 = 47821;

/// Nom de l'exécutable de l'agent : sert à le lancer, et à vérifier qu'on
/// n'arrête jamais un autre processus que lui.
const NOM_AGENT: &str = if cfg!(windows) { "solo-agent.exe" } else { "solo-agent" };

/// Ce que le démarrage a constaté et que l'interface doit afficher (agent resté
/// périmé, impossible à remplacer…). Lu par `contexte_agent`.
static AVERTISSEMENT: Mutex<Option<String>> = Mutex::new(None);

/// Ce dont le front a besoin pour parler à l'agent.
#[derive(Serialize)]
pub struct ContexteAgent {
    /// Racine des appels, ex. `http://127.0.0.1:47821`.
    pub base: String,
    // SECURITY: le jeton ne sort d'ici que vers la webview de l'app, par l'IPC
    // local — jamais dans un log, jamais sur le réseau. Il autorise l'accès à
    // l'API locale, pas au coffre-fort : les secrets restent chiffrés en base.
    pub jeton: String,
    /// Un problème de démarrage à montrer à l'utilisateur, s'il y en a un.
    pub avertissement: Option<String>,
}

/// Ce que la sonde `/sante` dit de l'agent qui écoute.
struct Sante {
    /// Absente chez un agent antérieur à l'empreinte : il est donc périmé.
    empreinte: Option<String>,
    pid: Option<u32>,
}

/// Un agent écoute-t-il déjà ? On teste la connexion plutôt que la sonde HTTP :
/// c'est suffisant pour décider s'il faut en lancer un, et sans dépendance.
fn agent_ecoute() -> bool {
    let adresse = SocketAddrV4::new(Ipv4Addr::LOCALHOST, PORT);
    TcpStream::connect_timeout(&adresse.into(), Duration::from_millis(300)).is_ok()
}

/// Lit `/sante` en HTTP/1.1 brut : une seule requête, sur la boucle locale, au
/// démarrage — un client HTTP complet serait une dépendance pour vingt lignes.
fn lire_sante() -> Option<Sante> {
    let adresse = SocketAddrV4::new(Ipv4Addr::LOCALHOST, PORT);
    let mut flux = TcpStream::connect_timeout(&adresse.into(), Duration::from_millis(500)).ok()?;
    flux.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    flux.write_all(b"GET /sante HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut reponse = String::new();
    flux.read_to_string(&mut reponse).ok()?;
    let corps = reponse.split_once("\r\n\r\n")?.1;
    let json: serde_json::Value = serde_json::from_str(corps.trim()).ok()?;
    Some(Sante {
        empreinte: json["empreinte"].as_str().map(str::to_owned),
        pid: json["pid"].as_u64().and_then(|p| u32::try_from(p).ok()),
    })
}

/// L'agent qui écoute a-t-il la même empreinte que cette fenêtre ?
fn agent_a_jour() -> bool {
    let attendue = solo_agent::empreinte();
    lire_sante().and_then(|s| s.empreinte).as_deref() == Some(attendue.as_str())
}

/// Chemin du binaire de l'agent : à côté de la fenêtre (en développement comme
/// dans le bundle, les deux exécutables sont voisins).
fn binaire_agent() -> AppResult<PathBuf> {
    let exe = std::env::current_exe().map_err(anyhow::Error::from)?;
    let dossier = exe
        .parent()
        .ok_or_else(|| anyhow::anyhow!("exécutable sans dossier parent"))?;
    let chemin = dossier.join(NOM_AGENT);
    if !chemin.exists() {
        return Err(anyhow::anyhow!(
            "agent introuvable : {} — lance `cargo build -p solo-agent`",
            chemin.display()
        )
        .into());
    }
    Ok(chemin)
}

/// Le pid du processus qui écoute sur le port de l'agent, pour un agent trop
/// ancien pour publier le sien.
#[cfg(windows)]
fn pid_ecoutant() -> Option<u32> {
    let sortie = Command::new("netstat").args(["-ano", "-p", "TCP"]).output().ok()?;
    let texte = String::from_utf8_lossy(&sortie.stdout);
    let local = format!("127.0.0.1:{PORT}");
    texte.lines().find_map(|ligne| {
        let colonnes: Vec<&str> = ligne.split_whitespace().collect();
        (colonnes.len() >= 5 && colonnes[1] == local && colonnes[3] == "LISTENING")
            .then(|| colonnes[4].parse().ok())
            .flatten()
    })
}

#[cfg(not(windows))]
fn pid_ecoutant() -> Option<u32> {
    let sortie = Command::new("lsof")
        .args(["-t", &format!("-iTCP:{PORT}"), "-sTCP:LISTEN"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&sortie.stdout).lines().next()?.trim().parse().ok()
}

/// Le processus `pid` est-il bien un agent Solo ?
#[cfg(windows)]
fn est_un_agent(pid: u32) -> bool {
    Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .map(|s| String::from_utf8_lossy(&s.stdout).to_lowercase().contains(NOM_AGENT))
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn est_un_agent(pid: u32) -> bool {
    Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "comm="])
        .output()
        .map(|s| String::from_utf8_lossy(&s.stdout).trim().ends_with(NOM_AGENT))
        .unwrap_or(false)
}

/// Arrête l'agent qui écoute, puis attend que le port se libère.
///
// SECURITY: le pid vient d'une réponse réseau locale ou de `netstat` ; on ne
// l'arrête qu'après avoir vérifié que l'exécutable est bien `solo-agent`. Un
// autre programme qui occuperait le port ne peut donc pas obtenir de la fenêtre
// qu'elle tue un processus arbitraire. L'arrêt est brutal, mais la base est en
// SQLite transactionnel : une écriture interrompue est annulée, pas corrompue.
fn arreter_agent(pid_annonce: Option<u32>) -> AppResult<()> {
    let pid = pid_annonce
        .or_else(pid_ecoutant)
        .ok_or_else(|| anyhow::anyhow!("impossible de trouver le processus de l'ancien agent"))?;
    if !est_un_agent(pid) {
        return Err(anyhow::anyhow!(
            "le port {PORT} est occupé par un autre programme que solo-agent (pid {pid})"
        )
        .into());
    }
    let statut = if cfg!(windows) {
        Command::new("taskkill").args(["/PID", &pid.to_string(), "/F"]).status()
    } else {
        Command::new("kill").arg(pid.to_string()).status()
    }
    .map_err(anyhow::Error::from)?;
    if !statut.success() {
        return Err(anyhow::anyhow!("l'ancien agent (pid {pid}) refuse de s'arrêter").into());
    }
    for _ in 0..30 {
        if !agent_ecoute() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(anyhow::anyhow!("l'ancien agent (pid {pid}) occupe toujours le port").into())
}

/// Lance l'agent voisin, détaché, et attend qu'il écoute.
///
/// Détaché est le point important : fermer la fenêtre ne doit pas le tuer, sinon
/// la synchronisation et le déport d'action s'arrêteraient avec elle.
fn lancer_agent() -> AppResult<()> {
    let mut commande = Command::new(binaire_agent()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP : survit à la fenêtre,
        // et pas de console qui s'ouvre.
        commande.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    commande.spawn().map_err(anyhow::Error::from)?;

    // L'agent applique les migrations au démarrage : on lui laisse le temps
    // d'ouvrir son écoute avant que le front ne commence à l'appeler.
    for _ in 0..50 {
        if agent_ecoute() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(anyhow::anyhow!("l'agent n'a pas répondu dans les 5 secondes").into())
}

fn avertir(message: String) {
    eprintln!("{message}");
    if let Ok(mut a) = AVERTISSEMENT.lock() {
        *a = Some(message);
    }
}

/// S'assure qu'un agent **à jour** tourne : en lance un s'il n'y en a pas,
/// remplace celui qui écoute s'il est périmé.
///
/// Un agent qui reste périmé après remplacement (le binaire voisin n'a pas été
/// recompilé) n'empêche pas d'ouvrir la fenêtre : l'interface affiche pourquoi
/// certaines commandes échoueront, et comment y remédier.
pub fn assurer_agent() -> AppResult<()> {
    if !agent_ecoute() {
        lancer_agent()?;
    } else if !agent_a_jour() {
        let sante = lire_sante();
        if let Err(e) = arreter_agent(sante.and_then(|s| s.pid)) {
            avertir(format!(
                "L'agent Solo en cours d'exécution est plus ancien que cette fenêtre, \
                 et il n'a pas pu être remplacé : {e}. Arrêtez solo-agent puis relancez Solo."
            ));
            return Ok(());
        }
        lancer_agent()?;
    }
    if !agent_a_jour() {
        avertir(format!(
            "L'agent Solo ({}) est plus ancien que cette fenêtre : certaines commandes \
             répondront « commande inconnue » et les nouveaux gabarits ne seront pas \
             écrits. Recompilez-le avec `cargo build -p solo-agent`, puis relancez Solo.",
            binaire_agent().map(|c| c.display().to_string()).unwrap_or_default()
        ));
    }
    Ok(())
}

/// Adresse + jeton, lus dans le dossier de données partagé avec l'agent.
#[tauri::command]
pub fn contexte_agent() -> AppResult<ContexteAgent> {
    let dossier = solo_agent::emplacement::dossier_donnees().map_err(|e| {
        anyhow::anyhow!("dossier de données introuvable : {e}")
    })?;
    let jeton = solo_agent::jeton::charger_ou_creer(&dossier).map_err(anyhow::Error::from)?;
    let avertissement = AVERTISSEMENT.lock().ok().and_then(|a| a.clone());
    Ok(ContexteAgent {
        base: format!("http://127.0.0.1:{PORT}"),
        jeton,
        avertissement,
    })
}

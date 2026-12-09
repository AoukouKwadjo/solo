//! Solo au téléphone — la coquille native du client web.
//!
//! L'app montre **la même interface** que la PWA (`mobile.html`, embarquée dans
//! l'APK) et parle au **même agent**, celui de la machine, par la porte réseau
//! Tailscale (`solo-agent/src/reseau.rs`). Elle n'a ni base, ni logique métier :
//! ce qu'elle ajoute au navigateur, c'est l'appareil photo pour scanner le QR
//! code du jumelage, et une place à elle pour garder ce jumelage.
//!
//! Le contrat avec l'interface est celui de la fenêtre du bureau :
//! `contexte_agent` rend `{ base, jeton }`. Seuls changent l'adresse (Tailscale
//! au lieu de la boucle locale) et le jeton (celui de l'appareil, jamais le
//! jeton maître).
//!
//! **Hors connexion**, l'app lit une **copie** de la base (`copie.db`, dans son
//! dossier privé), reçue d'une traite de l'agent (`/instantane`) : ce qui voyage
//! et rien d'autre (`solo_core::instantane`). Elle y répond par **le même
//! répartiteur** que l'agent (`solo_agent::ipc::appeler`), avec le profil d'un
//! appareil : même commande, même réponse qu'au bureau.

use std::net::Ipv4Addr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use solo_agent::capacites::Capacites;
use solo_core::db::Db;

/// Ce que le scan du QR code apporte, et ce que l'app garde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jumelage {
    /// `http://100.x.y.z:47821` — l'agent de la machine, par Tailscale.
    pub base: String,
    pub jeton: String,
}

/// Ce que l'interface reçoit : le contrat de la fenêtre du bureau, plus
/// `appareil` — un 401 veut alors dire « révoqué », et il faut rejumeler.
#[derive(Serialize)]
struct ContexteAgent {
    base: String,
    jeton: String,
    appareil: bool,
}

/// Une adresse de la plage que Tailscale attribue (CGNAT, 100.64.0.0/10).
/// Même règle que l'agent : un QR code qui viserait une autre adresse n'est pas
/// un jumelage Solo.
fn est_tailscale(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

/// Lit l'adresse d'un QR code de jumelage :
/// `http://100.x.y.z:47821/mobile.html#jumelage=<64 hexa>`.
///
// SECURITY: on ne range que ce qui a exactement la forme d'un jumelage — en
// clair HTTP vers une adresse Tailscale (le chiffrement est celui de WireGuard),
// et un jeton de 256 bits en hexadécimal. Un QR code piégé qui viserait un
// serveur public ne deviendrait pas l'agent de l'app.
pub fn analyser(adresse: &str) -> Result<Jumelage, String> {
    let refus = || {
        "ce n'est pas un QR code de jumelage Solo : dans Solo, sur ta machine, ouvre « Mes appareils » et affiche le QR code".to_string()
    };
    let reste = adresse.trim().strip_prefix("http://").ok_or_else(refus)?;
    let (hote, reste) = reste.split_once('/').ok_or_else(refus)?;
    let (ip, port) = hote.split_once(':').unwrap_or((hote, "47821"));
    let ip: Ipv4Addr = ip.parse().map_err(|_| refus())?;
    let port: u16 = port.parse().map_err(|_| refus())?;
    if !est_tailscale(ip) {
        return Err(format!(
            "{ip} n'est pas une adresse Tailscale : le jumelage ne passe que par ton réseau privé"
        ));
    }
    let jeton = reste.split_once("#jumelage=").map(|(_, j)| j).ok_or_else(refus)?;
    if jeton.len() != 64 || !jeton.bytes().all(|o| matches!(o, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(refus());
    }
    Ok(Jumelage { base: format!("http://{ip}:{port}"), jeton: jeton.to_string() })
}

fn fichier(app: &AppHandle) -> Result<PathBuf, String> {
    let dossier = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(dossier.join("jumelage.json"))
}

// SECURITY: le jeton est rangé dans le dossier **privé** de l'app — sur Android,
// aucune autre application ne peut le lire. C'est le niveau retenu pour la PWA
// (le stockage du navigateur) ; le Keystore Android est une étape ultérieure.
// Le jeton ne donne que le profil restreint de l'agent, et se révoque depuis la
// machine.
fn lire(app: &AppHandle) -> Result<Option<Jumelage>, String> {
    let chemin = fichier(app)?;
    match std::fs::read_to_string(&chemin) {
        Ok(texte) => Ok(serde_json::from_str(&texte).ok()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("jumelage illisible : {e}")),
    }
}

fn ecrire(app: &AppHandle, j: &Jumelage) -> Result<(), String> {
    let chemin = fichier(app)?;
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier).map_err(|e| e.to_string())?;
    }
    let texte = serde_json::to_string(j).map_err(|e| e.to_string())?;
    std::fs::write(&chemin, texte).map_err(|e| format!("jumelage non enregistré : {e}"))
}

/// Où joindre l'agent, et avec quel jeton. Sans jumelage, l'interface montre
/// l'écran de jumelage au lieu d'appeler.
#[tauri::command]
fn contexte_agent(app: AppHandle) -> Result<ContexteAgent, String> {
    let j = lire(&app)?.ok_or("ce téléphone n'est pas encore jumelé")?;
    Ok(ContexteAgent { base: j.base, jeton: j.jeton, appareil: true })
}

/// L'adresse de l'agent jumelé, sans le jeton — l'interface n'a besoin que de
/// savoir s'il y en a un.
#[tauri::command]
fn etat_jumelage(app: AppHandle) -> Result<Option<String>, String> {
    Ok(lire(&app)?.map(|j| j.base))
}

/// Range le jumelage lu dans un QR code (ou une adresse collée).
#[tauri::command]
fn jumeler(app: AppHandle, adresse: String) -> Result<String, String> {
    let j = analyser(&adresse)?;
    ecrire(&app, &j)?;
    Ok(j.base)
}

/// Oublie le jumelage : révoqué depuis la machine, ou à refaire.
#[tauri::command]
fn oublier_jumelage(app: AppHandle) -> Result<(), String> {
    match std::fs::remove_file(fichier(&app)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

// ── La copie hors connexion ─────────────────────────────────────────────────

/// La base de la copie, ouverte à la première lecture.
#[derive(Default)]
struct Copie(tokio::sync::Mutex<Option<Db>>);

/// Ce que l'interface sait de la copie : quand elle a été reçue, et sa taille.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct EtatCopie {
    /// Millisecondes depuis l'époque Unix.
    le: u64,
    taille: u64,
}

fn dossier(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

fn retirer(chemin: &std::path::Path) {
    for suffixe in ["", "-wal", "-shm"] {
        let mut c = chemin.as_os_str().to_owned();
        c.push(suffixe);
        let _ = std::fs::remove_file(PathBuf::from(c));
    }
}

/// Répond à une commande **sur la copie**, comme l'agent y répondrait à un
/// appareil.
///
// SECURITY: même profil que la porte réseau (`Capacites::appareil` : ni runner,
// ni coffre, ni disque) et mêmes commandes interdites. La copie ne contient
// d'ailleurs ni secret ni appareil (`solo_core::instantane`).
#[tauri::command]
async fn ipc_local(app: AppHandle, copie: State<'_, Copie>, commande: String, args: Value) -> Result<Value, String> {
    if solo_agent::ipc::RESERVEES_MACHINE.contains(&commande.as_str()) {
        return Err("commande réservée à la machine".into());
    }
    let db = {
        let mut garde = copie.0.lock().await;
        match garde.as_ref() {
            Some(db) => db.clone(),
            None => {
                let chemin = dossier(&app)?.join("copie.db");
                if !chemin.exists() {
                    return Err("aucune copie hors ligne sur ce téléphone : ouvre l'app une fois connectée à ta machine".into());
                }
                let db = solo_core::db::connect(&chemin).await.map_err(|e| e.to_string())?;
                *garde = Some(db.clone());
                db
            }
        }
    };
    solo_agent::ipc::appeler(&db, &Capacites::appareil(), &commande, args)
        .await
        .map_err(|e| e.to_string())
}

/// Demande la copie à la machine et remplace celle du téléphone.
///
/// Tout se fait ici, en flux vers le disque : la page n'en voit aucun octet.
/// Les lui faire transmettre (8,9 Mo) bloquait l'interface **8 secondes** à
/// chaque ouverture — sur Android, le passage de la page à Rust sérialise les
/// octets un par un, sur le fil de l'interface. La nouvelle copie n'écrase
/// l'ancienne qu'une fois vérifiée : elle s'ouvre avec les migrations de
/// **cette** app.
///
// SECURITY: le jeton d'appareil ne quitte pas l'app (il est lu dans le
// jumelage, ici) ; la copie vient de l'agent jumelé, par Tailscale.
#[tauri::command]
async fn actualiser_copie(app: AppHandle, copie: State<'_, Copie>) -> Result<EtatCopie, String> {
    let j = lire(&app)?.ok_or("ce téléphone n'est pas jumelé")?;
    let hote = j.base.strip_prefix("http://").ok_or("adresse de la machine illisible")?.to_string();
    let dossier = dossier(&app)?;
    std::fs::create_dir_all(&dossier).map_err(texte)?;
    let chemin = dossier.join("copie.db");
    let neuf = dossier.join("copie.neuf.db");
    retirer(&neuf);
    let destination = neuf.clone();
    let taille = tauri::async_runtime::spawn_blocking(move || {
        let requete = Requete { hote: &hote, methode: "POST", chemin: "/instantane", jeton: Some(&j.jeton) };
        recevoir(&requete, &destination, |_, _| {})
    })
    .await
    .map_err(texte)??;

    let mut entete = [0u8; 16];
    let sqlite = std::fs::File::open(&neuf)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut entete))
        .is_ok()
        && &entete == b"SQLite format 3\0";
    if !sqlite {
        retirer(&neuf);
        return Err("ce n'est pas une copie de la base de Solo".into());
    }
    match solo_core::db::connect(&neuf).await {
        Ok(db) => db.close().await,
        Err(e) => {
            retirer(&neuf);
            return Err(format!(
                "copie illisible par cette version de l'app ({e}) : mets l'app à jour depuis la liste des projets"
            ));
        }
    }
    let mut garde = copie.0.lock().await;
    if let Some(db) = garde.take() {
        db.close().await;
    }
    retirer(&chemin);
    std::fs::rename(&neuf, &chemin).map_err(|e| format!("copie non remplacée : {e}"))?;
    let le = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    let etat = EtatCopie { le, taille };
    std::fs::write(dossier.join("copie.json"), serde_json::to_string(&etat).map_err(texte)?).map_err(texte)?;
    Ok(etat)
}

/// Quand la copie a été reçue, s'il y en a une.
#[tauri::command]
fn etat_copie(app: AppHandle) -> Result<Option<EtatCopie>, String> {
    match std::fs::read_to_string(dossier(&app)?.join("copie.json")) {
        Ok(texte) => Ok(serde_json::from_str(&texte).ok()),
        Err(_) => Ok(None),
    }
}

// ── La mise à jour, dans l'app ──────────────────────────────────────────────

/// L'avancement du téléchargement, émis toutes les Mo (`maj-progression`).
#[derive(Clone, Serialize)]
struct Progression {
    recu: u64,
    total: Option<u64>,
}

fn texte<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Télécharge la nouvelle version **dans l'app** — `cache/maj/solo.apk` —
/// au lieu de l'ouvrir dans le navigateur. L'installation est ensuite confiée à
/// l'installateur d'Android (`MainActivity.Installateur`).
///
// SECURITY: seulement l'APK (`/solo.apk`), seulement depuis l'agent jumelé
// (adresse Tailscale vérifiée au jumelage). Le fichier ne devient `solo.apk`
// qu'entier : taille annoncée atteinte, et c'est bien une archive.
#[tauri::command]
async fn telecharger_mise_a_jour(app: AppHandle, chemin: String) -> Result<u64, String> {
    let apk = chemin == "/solo.apk" || chemin.starts_with("/solo.apk?");
    if !apk || chemin.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("seule la mise à jour de Solo se télécharge ici".into());
    }
    let j = lire(&app)?.ok_or("ce téléphone n'est pas jumelé")?;
    let hote = j.base.strip_prefix("http://").ok_or("adresse de la machine illisible")?.to_string();
    let dossier = app.path().app_cache_dir().map_err(texte)?.join("maj");
    tauri::async_runtime::spawn_blocking(move || telecharger(&app, &hote, &chemin, &dossier))
        .await
        .map_err(texte)?
}

fn telecharger(app: &AppHandle, hote: &str, chemin: &str, dossier: &std::path::Path) -> Result<u64, String> {
    std::fs::create_dir_all(dossier).map_err(texte)?;
    let partiel = dossier.join("solo.apk.part");
    let fin = dossier.join("solo.apk");
    let _ = std::fs::remove_file(&partiel);
    let requete = Requete { hote, methode: "GET", chemin, jeton: None };
    let recu = recevoir(&requete, &partiel, |recu, total| {
        let _ = app.emit("maj-progression", Progression { recu, total });
    })?;
    let mut entete = [0u8; 2];
    let archive = std::fs::File::open(&partiel)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut entete))
        .is_ok()
        && &entete == b"PK";
    if !archive {
        let _ = std::fs::remove_file(&partiel);
        return Err("le fichier reçu n'est pas une application : réessaie".into());
    }
    let _ = std::fs::remove_file(&fin);
    std::fs::rename(&partiel, &fin).map_err(texte)?;
    Ok(recu)
}

/// Une requête vers l'agent jumelé.
struct Requete<'a> {
    hote: &'a str,
    methode: &'a str,
    chemin: &'a str,
    jeton: Option<&'a str>,
}

/// Envoie la requête et écrit la réponse **en flux** dans `destination` —
/// jamais tout en mémoire. Un HTTP/1.1 écrit à la main, sans dépendance :
/// l'agent répond toujours avec une longueur (`Content-Length`). Échoue, et
/// efface le fichier, si la réponse n'est pas un 200 entier. `avancer` reçoit
/// l'avancement toutes les Mo, puis à la fin.
fn recevoir(
    r: &Requete,
    destination: &std::path::Path,
    mut avancer: impl FnMut(u64, Option<u64>),
) -> Result<u64, String> {
    use std::io::{BufRead, BufReader, Read, Write};

    let mut flux = std::net::TcpStream::connect(r.hote).map_err(|e| format!("machine injoignable : {e}"))?;
    flux.set_read_timeout(Some(std::time::Duration::from_secs(30))).map_err(texte)?;
    let jeton = r.jeton.map(|j| format!("X-Bridge-Token: {j}\r\n")).unwrap_or_default();
    write!(
        flux,
        "{} {} HTTP/1.1\r\nHost: {}\r\n{jeton}Content-Length: 0\r\nConnection: close\r\nAccept-Encoding: identity\r\n\r\n",
        r.methode, r.chemin, r.hote
    )
    .map_err(texte)?;
    let mut lecteur = BufReader::new(flux);
    let mut ligne = String::new();
    lecteur.read_line(&mut ligne).map_err(texte)?;
    if ligne.split_whitespace().nth(1) != Some("200") {
        return Err(format!("la machine a répondu « {} »", ligne.trim()));
    }
    let mut total: Option<u64> = None;
    loop {
        ligne.clear();
        lecteur.read_line(&mut ligne).map_err(texte)?;
        let l = ligne.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((nom, valeur)) = l.split_once(':') {
            if nom.eq_ignore_ascii_case("content-length") {
                total = valeur.trim().parse().ok();
            } else if nom.eq_ignore_ascii_case("transfer-encoding") {
                return Err("réponse en morceaux inattendue : recompile l'agent".into());
            }
        }
    }

    let resultat = (|| {
        let mut sortie = std::fs::File::create(destination).map_err(texte)?;
        let mut tampon = vec![0u8; 256 * 1024];
        let (mut recu, mut annonce) = (0u64, 0u64);
        loop {
            let n = lecteur.read(&mut tampon).map_err(|e| format!("téléchargement interrompu : {e}"))?;
            if n == 0 {
                break;
            }
            sortie.write_all(&tampon[..n]).map_err(texte)?;
            recu += n as u64;
            if recu - annonce >= 1 << 20 {
                annonce = recu;
                avancer(recu, total);
            }
        }
        sortie.flush().map_err(texte)?;
        if total.is_some_and(|t| t != recu) {
            return Err("téléchargement incomplet : réessaie".to_string());
        }
        avancer(recu, total);
        Ok(recu)
    })();
    if resultat.is_err() {
        let _ = std::fs::remove_file(destination);
    }
    resultat
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let constructeur = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    // La caméra n'existe qu'au téléphone ; sur le bureau (pour essayer), on
    // colle l'adresse.
    #[cfg(mobile)]
    let constructeur = constructeur.plugin(tauri_plugin_barcode_scanner::init());
    constructeur
        .manage(Copie::default())
        .invoke_handler(tauri::generate_handler![
            contexte_agent,
            etat_jumelage,
            jumeler,
            oublier_jumelage,
            ipc_local,
            actualiser_copie,
            etat_copie,
            telecharger_mise_a_jour
        ])
        .run(tauri::generate_context!())
        .expect("l'app Solo n'a pas pu démarrer");
}

#[cfg(test)]
mod tests {
    use super::*;

    const JETON: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn le_qr_code_de_mes_appareils_est_compris() {
        let j = analyser(&format!("http://100.101.102.103:47821/mobile.html#jumelage={JETON}"))
            .unwrap();
        assert_eq!(j.base, "http://100.101.102.103:47821");
        assert_eq!(j.jeton, JETON);
        // Collée avec des blancs autour : même résultat.
        assert!(analyser(&format!("  http://100.64.0.1:47821/mobile.html#jumelage={JETON}\n")).is_ok());
    }

    #[test]
    fn hors_de_tailscale_rien_n_est_range() {
        for hote in ["192.168.1.10", "8.8.8.8", "100.128.0.1", "exemple.com"] {
            let a = format!("http://{hote}:47821/mobile.html#jumelage={JETON}");
            assert!(analyser(&a).is_err(), "{hote} ne doit pas être accepté");
        }
        let https = format!("https://100.64.0.1:47821/mobile.html#jumelage={JETON}");
        assert!(analyser(&https).is_err());
    }

    #[test]
    fn un_jeton_mal_forme_est_refuse() {
        for jeton in ["", "abc", &JETON.to_uppercase(), &format!("{JETON}00")] {
            let a = format!("http://100.64.0.1:47821/mobile.html#jumelage={jeton}");
            assert!(analyser(&a).is_err(), "« {jeton} » ne doit pas être accepté");
        }
        assert!(analyser("http://100.64.0.1:47821/mobile.html").is_err());
    }
}

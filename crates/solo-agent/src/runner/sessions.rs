//! **Sessions de terminal** : une commande lancée dont on garde la sortie, pour
//! la suivre en temps réel depuis l'interface (onglet Lancement › Exécution).
//!
//! `lancer_commande` lâche un processus détaché et n'en sait plus rien : une
//! commande qui échoue échoue en silence. Ici, le processus est démarré avec sa
//! sortie standard et d'erreur **capturées** ; deux fils les lisent ligne à
//! ligne dans un tampon borné, un troisième guette la fin. L'interface vient
//! lire ce qui est nouveau depuis un rang (`lire(id, depuis)`) : le registre
//! ignore qui le lit, comme le journal (S45).
//!
//! Rien n'est écrit sur disque : la sortie vit en mémoire, le temps de la
//! session, et disparaît quand on la ferme ou que l'agent s'arrête.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::error::AppResult;

/// Au-delà, les plus anciennes lignes cèdent la place : un serveur qui tourne
/// une journée ne doit pas remplir la mémoire de l'agent.
const LIGNES_MAX: usize = 5000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Flux {
    Sortie,
    Erreur,
    /// Ce que l'agent dit lui-même : démarrage, fin, arrêt.
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ligne {
    pub rang: u64,
    pub flux: Flux,
    pub texte: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "etat", rename_all = "lowercase")]
pub enum Etat {
    EnCours,
    Terminee { code: i32 },
    Arretee,
    Echec { message: String },
}

/// Une session, sans ses lignes : ce que montre un onglet.
#[derive(Debug, Clone, Serialize)]
pub struct ResumeSession {
    pub id: u64,
    pub titre: String,
    pub commande: String,
    pub cwd: Option<String>,
    /// Millisecondes depuis l'époque Unix.
    pub debut: u64,
    #[serde(flatten)]
    pub etat: Etat,
    /// Le rang de la prochaine ligne : un client à jour l'a déjà atteint.
    pub suivant: u64,
}

/// Ce qui est arrivé depuis un rang.
#[derive(Debug, Serialize)]
pub struct Lecture {
    pub lignes: Vec<Ligne>,
    pub suivant: u64,
    /// Des lignes plus anciennes que `depuis` ont été perdues (tampon plein).
    pub tronque: bool,
    #[serde(flatten)]
    pub etat: Etat,
}

struct Session {
    resume: ResumeSession,
    lignes: VecDeque<Ligne>,
    enfant: Option<Child>,
}

impl Session {
    fn ajouter(&mut self, flux: Flux, texte: String) {
        let rang = self.resume.suivant;
        self.resume.suivant += 1;
        self.lignes.push_back(Ligne { rang, flux, texte });
        while self.lignes.len() > LIGNES_MAX {
            self.lignes.pop_front();
        }
    }
}

type Partagee = Arc<Mutex<Session>>;

fn registre() -> &'static Mutex<Vec<(u64, Partagee)>> {
    static R: OnceLock<Mutex<Vec<(u64, Partagee)>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Vec::new()))
}

fn prochain_id() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn maintenant_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn verrou<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // Un fil lecteur qui a paniqué ne doit pas rendre toutes les sessions
    // illisibles : la donnée reste cohérente ligne à ligne.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn trouver(id: u64) -> AppResult<Partagee> {
    verrou(registre())
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, s)| s.clone())
        .ok_or_else(|| anyhow::anyhow!("session {id} introuvable").into())
}

/// Retire les codes de couleur ANSI : l'écran les afficherait en clair.
fn sans_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if c != '\r' {
            out.push(c);
        }
    }
    out
}

fn lire_flux(flux: impl Read + Send + 'static, session: Partagee, genre: Flux) {
    std::thread::spawn(move || {
        let mut lecteur = BufReader::new(flux);
        let mut tampon = Vec::new();
        loop {
            tampon.clear();
            match lecteur.read_until(b'\n', &mut tampon) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let texte = sans_ansi(&String::from_utf8_lossy(&tampon));
                    let texte = texte.trim_end_matches('\n').to_string();
                    verrou(&session).ajouter(genre.clone(), texte);
                }
            }
        }
    });
}

/// Démarre `commande` dans `cwd` et rend l'id de sa session.
// SECURITY: exécute une commande arbitraire, comme `lancer_commande` : c'est
// l'UI qui confirme les actions sensibles (architecture.md). La sortie peut
// contenir des valeurs sensibles : elle reste en mémoire, n'est jamais écrite
// sur disque ni journalisée, et ne sort que vers un client authentifié par le
// jeton (`X-Bridge-Token`).
pub fn demarrer(titre: &str, commande: &str, cwd: Option<&str>) -> AppResult<u64> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        // `chcp 65001` : sans lui, la console répond dans la page de code OEM
        // et les accents arrivent illisibles.
        c.args(["/C", &format!("chcp 65001 >nul & {commande}")]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", commande]);
        c
    };
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW : la sortie va à l'onglet, pas à une console.
        cmd.creation_flags(0x0800_0000);
    }

    let id = prochain_id();
    let session = Arc::new(Mutex::new(Session {
        resume: ResumeSession {
            id,
            titre: titre.to_string(),
            commande: commande.to_string(),
            cwd: cwd.map(str::to_string),
            debut: maintenant_ms(),
            etat: Etat::EnCours,
            suivant: 0,
        },
        lignes: VecDeque::new(),
        enfant: None,
    }));
    verrou(registre()).push((id, session.clone()));

    match cmd.spawn() {
        Err(e) => {
            let mut s = verrou(&session);
            s.ajouter(Flux::Info, format!("Impossible de démarrer : {e}"));
            s.resume.etat = Etat::Echec { message: e.to_string() };
        }
        Ok(mut enfant) => {
            if let Some(o) = enfant.stdout.take() {
                lire_flux(o, session.clone(), Flux::Sortie);
            }
            if let Some(e) = enfant.stderr.take() {
                lire_flux(e, session.clone(), Flux::Erreur);
            }
            {
                let mut s = verrou(&session);
                s.ajouter(Flux::Info, format!("$ {commande}"));
                s.enfant = Some(enfant);
            }
            guetter_la_fin(session);
        }
    }
    Ok(id)
}

fn guetter_la_fin(session: Partagee) {
    std::thread::spawn(move || loop {
        {
            let mut s = verrou(&session);
            let fini = match s.enfant.as_mut() {
                None => true,
                Some(e) => match e.try_wait() {
                    Ok(Some(statut)) => {
                        let code = statut.code().unwrap_or(-1);
                        if s.resume.etat == Etat::EnCours {
                            s.resume.etat = Etat::Terminee { code };
                            s.ajouter(Flux::Info, format!("Terminé (code {code})."));
                        }
                        true
                    }
                    Ok(None) => false,
                    Err(e) => {
                        s.resume.etat = Etat::Echec { message: e.to_string() };
                        true
                    }
                },
            };
            if fini {
                s.enfant = None;
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    });
}

/// Toutes les sessions, les plus récentes en dernier.
pub fn lister() -> Vec<ResumeSession> {
    verrou(registre())
        .iter()
        .map(|(_, s)| verrou(s).resume.clone())
        .collect()
}

/// Les lignes de rang `>= depuis`.
pub fn lire(id: u64, depuis: u64) -> AppResult<Lecture> {
    let session = trouver(id)?;
    let s = verrou(&session);
    let premier = s.lignes.front().map(|l| l.rang).unwrap_or(s.resume.suivant);
    Ok(Lecture {
        lignes: s.lignes.iter().filter(|l| l.rang >= depuis).cloned().collect(),
        suivant: s.resume.suivant,
        tronque: depuis < premier,
        etat: s.resume.etat.clone(),
    })
}

/// Arrête le processus **et ses descendants** : `cmd /C php artisan serve`
/// laisserait sinon `php` tourner une fois `cmd` tué.
pub fn arreter(id: u64) -> AppResult<()> {
    let session = trouver(id)?;
    let mut s = verrou(&session);
    if let Some(enfant) = s.enfant.as_mut() {
        if cfg!(windows) {
            let mut kill = Command::new("taskkill");
            kill.args(["/PID", &enfant.id().to_string(), "/T", "/F"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                kill.creation_flags(0x0800_0000);
            }
            let _ = kill.output();
        } else {
            let _ = enfant.kill();
        }
        s.resume.etat = Etat::Arretee;
        s.ajouter(Flux::Info, "Arrêté.".to_string());
    }
    Ok(())
}

/// Retire une session du registre ; l'arrête d'abord si elle tourne encore.
pub fn fermer(id: u64) -> AppResult<()> {
    arreter(id)?;
    verrou(registre()).retain(|(i, _)| *i != id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attendre_la_fin(id: u64) -> Lecture {
        for _ in 0..100 {
            let l = lire(id, 0).unwrap();
            if l.etat != Etat::EnCours {
                // Les fils lecteurs peuvent finir juste après le processus.
                std::thread::sleep(Duration::from_millis(100));
                return lire(id, 0).unwrap();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("la session {id} ne s'est pas terminée");
    }

    #[test]
    fn une_session_capture_la_sortie_et_le_code() {
        let id = demarrer("essai", "echo bonjour", None).unwrap();
        let l = attendre_la_fin(id);
        assert_eq!(l.etat, Etat::Terminee { code: 0 });
        assert!(l.lignes.iter().any(|x| x.flux == Flux::Sortie && x.texte.trim() == "bonjour"));
        // Lire depuis la fin ne rend rien de neuf.
        assert!(lire(id, l.suivant).unwrap().lignes.is_empty());
        fermer(id).unwrap();
        assert!(lire(id, 0).is_err());
    }

    #[test]
    fn un_echec_garde_son_code_et_sa_sortie_d_erreur() {
        let id = demarrer("essai", "commande-qui-n-existe-pas-solo", None).unwrap();
        let l = attendre_la_fin(id);
        assert!(matches!(l.etat, Etat::Terminee { code } if code != 0), "{:?}", l.etat);
        assert!(l.lignes.iter().any(|x| x.flux == Flux::Erreur));
        fermer(id).unwrap();
    }

    #[test]
    fn un_dossier_absent_est_un_echec_dit() {
        let id = demarrer("essai", "echo x", Some("Z:/n-existe/pas/solo")).unwrap();
        let l = lire(id, 0).unwrap();
        assert!(matches!(l.etat, Etat::Echec { .. }), "{:?}", l.etat);
        assert!(l.lignes.iter().any(|x| x.texte.starts_with("Impossible de démarrer")));
        fermer(id).unwrap();
    }

    #[test]
    fn les_couleurs_ansi_sont_retirees() {
        assert_eq!(sans_ansi("\u{1b}[32mOK\u{1b}[0m\r"), "OK");
    }
}

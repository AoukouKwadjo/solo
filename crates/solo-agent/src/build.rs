//! L'exécutable d'un accès, lancé sur la machine ou téléchargé au téléphone.
//!
//! Un accès qui déclare `build: <chemin>` mène à un fichier produit par un
//! script du projet (APK, installateur). Sur la machine, son bouton **lance**
//! le fichier ; au téléphone, il le **télécharge** par la porte Tailscale.
//!
//! ```text
//! téléphone ── lien_build ──► agent : accès déclaré ? chemin sûr ? fichier là ?
//!     │                          └─► jeton aléatoire (256 bits, 15 min)
//!     └── GET 100.x:47821/build/<jeton> ──► le fichier, d'un seul tenant
//! ```
//!
//! Le navigateur du téléphone télécharge sans en-tête d'authentification :
//! c'est le jeton du lien qui en tient lieu, comme pour le relais.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::extract::{Path as Chemin, Request};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use rand::RngCore;
use solo_core::projects::service as projets;
use tower_http::services::ServeFile;

/// La route du téléchargement, sur la porte Tailscale seulement.
pub const ROUTE: &str = "/build/{jeton}";

/// Le temps de toucher le lien, et de reprendre un téléchargement interrompu.
const DUREE: Duration = Duration::from_secs(15 * 60);

struct Lien {
    fichier: PathBuf,
    nom: String,
    expire: Instant,
}

fn liens() -> &'static Mutex<HashMap<String, Lien>> {
    static LIENS: OnceLock<Mutex<HashMap<String, Lien>>> = OnceLock::new();
    LIENS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// L'exécutable déclaré par l'accès, vérifié sur le disque.
pub struct Executable {
    pub fichier: PathBuf,
    pub version: Option<String>,
    /// `<projet>-<version>.<ext>`.
    pub nom: String,
    pub taille: u64,
}

/// Retrouve l'exécutable de l'accès `code`.
// SECURITY: l'appelant ne donne qu'un code d'accès, jamais un chemin. Le
// chemin vient de `.solo/acces.md`, passe `chemin_build` (relatif, sans `..`,
// extension d'exécutable), puis le fichier réel doit rester dans le dossier du
// projet une fois les liens symboliques résolus.
pub fn executable(
    racine: &str,
    projet: &str,
    code: &str,
    build: Option<projets::BuildAcces>,
) -> anyhow::Result<Executable> {
    let build = build.ok_or_else(|| {
        anyhow::anyhow!("l'accès « {code} » ne déclare pas d'exécutable (`build:`).")
    })?;
    let relatif = projets::chemin_build(&build.chemin).ok_or_else(|| {
        anyhow::anyhow!(
            "« {} » n'est pas un exécutable du projet : un chemin relatif, sans `..`, vers un fichier {}.",
            build.chemin,
            projets::EXTENSIONS_BUILD.join(", ")
        )
    })?;
    let racine = Path::new(racine)
        .canonicalize()
        .map_err(|e| anyhow::anyhow!("dossier du projet introuvable : {e}"))?;
    let fichier = racine.join(&relatif).canonicalize().map_err(|_| {
        anyhow::anyhow!(
            "« {} » n'existe pas encore : lance le build depuis Lancement, puis réessaie.",
            build.chemin
        )
    })?;
    if !fichier.starts_with(&racine) || !fichier.is_file() {
        anyhow::bail!("« {} » ne désigne pas un fichier du projet.", build.chemin);
    }
    let taille = fichier.metadata()?.len();
    let nom = projets::nom_telechargement(projet, build.version.as_deref(), &fichier);
    Ok(Executable {
        fichier,
        version: build.version,
        nom,
        taille,
    })
}

/// Un lien de téléchargement, valable un quart d'heure, sur la porte.
pub fn lien(porte: SocketAddr, exe: &Executable) -> String {
    let mut octets = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut octets);
    let jeton: String = octets.iter().map(|o| format!("{o:02x}")).collect();
    let maintenant = Instant::now();
    if let Ok(mut liens) = liens().lock() {
        liens.retain(|_, l| l.expire > maintenant);
        liens.insert(
            jeton.clone(),
            Lien {
                fichier: exe.fichier.clone(),
                nom: exe.nom.clone(),
                expire: maintenant + DUREE,
            },
        );
    }
    format!("http://{porte}/build/{jeton}")
}

/// La porte se ferme : plus aucun lien ne mène nulle part.
pub fn oublier_tous() {
    if let Ok(mut liens) = liens().lock() {
        liens.clear();
    }
}

/// Lance l'exécutable sur la machine. Un paquet que ce système ne sait pas
/// ouvrir (un APK sous Windows) est montré dans son dossier.
pub fn lancer(fichier: &Path) -> anyhow::Result<()> {
    let extension = fichier
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let lancable: &[&str] = if cfg!(windows) {
        &["exe", "msi", "msix", "appx", "appinstaller"]
    } else if cfg!(target_os = "macos") {
        &["dmg", "pkg"]
    } else {
        &["appimage", "deb", "rpm"]
    };
    let chemin = fichier.to_string_lossy().to_string();
    if lancable.contains(&extension.as_str()) {
        crate::runner::service::ouvrir(&chemin)?;
        return Ok(());
    }
    if cfg!(windows) {
        crate::runner::service::lancer_detache("explorer", &[format!("/select,{chemin}")], None)?;
    } else if cfg!(target_os = "macos") {
        crate::runner::service::lancer_detache("open", &["-R".into(), chemin], None)?;
    } else {
        let dossier = fichier.parent().unwrap_or(fichier).to_string_lossy().to_string();
        crate::runner::service::ouvrir(&dossier)?;
    }
    Ok(())
}

/// Sert le fichier d'un lien encore valable, d'un seul tenant.
pub async fn servir(Chemin(jeton): Chemin<String>, mut requete: Request) -> Response {
    use tower::ServiceExt;
    let trouve = liens().lock().ok().and_then(|liens| {
        liens
            .get(&jeton)
            .filter(|l| l.expire > Instant::now())
            .map(|l| (l.fichier.clone(), l.nom.clone()))
    });
    let Some((fichier, nom)) = trouve else {
        return (
            StatusCode::NOT_FOUND,
            "Lien expiré ou inconnu : redemande-le depuis Solo.",
        )
            .into_response();
    };
    // Pas de reprise par plages : deux constructions de même taille se
    // mélangeaient dans un même téléchargement (cf. `/solo.apk`).
    requete.headers_mut().remove(header::RANGE);
    requete.headers_mut().remove(header::IF_RANGE);
    let Ok(reponse) = ServeFile::new(&fichier).oneshot(requete).await;
    let mut reponse = reponse.into_response();
    let entetes = reponse.headers_mut();
    entetes.remove(header::ACCEPT_RANGES);
    entetes.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{nom}\"")) {
        entetes.insert(header::CONTENT_DISPOSITION, v);
    }
    if nom.ends_with(".apk") {
        entetes.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/vnd.android.package-archive"),
        );
    }
    reponse
}

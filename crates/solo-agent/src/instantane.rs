//! L'instantané servi au téléphone : de quoi être complet hors connexion.
//!
//! La copie se fabrique dans le cœur ([`solo_core::instantane::copier`], qui
//! n'ajoute à une base neuve que ce qui voyage) ; ici, on lui donne un fichier
//! jetable, on en lit les octets, et on l'efface.
//!
// SECURITY: servi **uniquement** sur la porte réseau (Tailscale), à un jeton
// d'appareil valide, vérifié à chaque requête (`security.md` n° 4 et 5). Rien
// de ce qui ne voyage pas n'est dans la copie (`security.md` n° 8) : le
// périmètre est celui de `extraction::CLASSEMENT`, plus la seule exception
// écrite dans `solo_core::instantane::EXCEPTIONS` (les notes).

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use solo_core::db::Db;

use crate::http::{Etat, EN_TETE_JETON};

/// Le chemin de la route, sur la porte réseau.
pub const ROUTE: &str = "/instantane";

/// Fabrique l'instantané et rend ses octets (un fichier SQLite complet).
pub async fn fabriquer(db: &Db) -> anyhow::Result<Vec<u8>> {
    let dossier = std::env::temp_dir().join(format!("solo-instantane-{}", solo_core::identite::nouvel_uid()));
    std::fs::create_dir_all(&dossier)?;
    let resultat = async {
        let chemin = dossier.join("copie.db");
        // La base neuve reçoit le schéma par les migrations, puis le contenu.
        let cible = solo_core::db::connect(&chemin).await?;
        cible.close().await;
        solo_core::instantane::copier(db, &chemin).await?;
        Ok::<_, anyhow::Error>(std::fs::read(&chemin)?)
    }
    .await;
    // Jamais laissé derrière soi, même après une erreur.
    let _ = std::fs::remove_dir_all(&dossier);
    resultat
}

/// `POST /instantane` — la copie, pour un appareil jumelé.
pub async fn servir(State(etat): State<Etat>, entetes: HeaderMap) -> Response {
    let presente = entetes
        .get(EN_TETE_JETON)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    match solo_core::appareil::authentifier(&etat.db, presente).await {
        Ok(Some(_)) => {}
        // SECURITY: même réponse pour un jeton absent, faux, révoqué — ou maître.
        Ok(None) => return (StatusCode::UNAUTHORIZED, "jeton invalide").into_response(),
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
    match fabriquer(&etat.db).await {
        Ok(octets) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/vnd.sqlite3"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            octets,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

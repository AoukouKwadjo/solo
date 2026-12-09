//! La surface HTTP de l'agent.
//!
//! Un seul serveur pour les deux déploiements à venir (machine, puis en ligne).
//! Deux routes seulement : une sonde de vie, et le contrat de commandes. Tout le
//! reste est du transport.
//!
// SECURITY: l'agent de machine écoute sur 127.0.0.1, et — seulement s'il y a
// des appareils jumelés — sur son adresse Tailscale (security.md 4, `reseau.rs`).
// Chaque appel au contrat exige `X-Bridge-Token`, vérifié à chaque requête et
// jamais mis en cache (security.md 5) : le jeton maître sur la boucle locale,
// un jeton d'appareil sur la porte réseau. L'adresse d'écoute est décidée par
// l'appelant : cette couche ne choisit pas d'interface.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

use solo_core::db::Db;

use crate::capacites::Capacites;
use crate::ipc;

/// En-tête d'authentification de l'API locale.
pub const EN_TETE_JETON: &str = "X-Bridge-Token";

/// Port d'écoute de l'agent de machine.
pub const PORT: u16 = 47821;

#[derive(Clone)]
pub struct Etat {
    pub db: Db,
    pub jeton: Arc<String>,
    /// Ce que ce déploiement a le droit de faire. Résolu **une fois** au
    /// démarrage : le profil d'un agent ne change pas en cours de route.
    pub capacites: Capacites,
}

/// Origines autorisées à appeler l'agent depuis un navigateur.
///
// SECURITY: liste explicite, jamais `*`. Le jeton est une authentification :
// une origine quelconque ne doit pas pouvoir lire nos réponses. Les deux
// premières sont la webview en développement, les deux suivantes la fenêtre
// packagée — `tauri://localhost` sur macOS et Linux, `http://tauri.localhost`
// sous Windows (WebView2 ne connaît pas les schémas personnalisés) —, la
// dernière l'app servie par l'agent lui-même.
const ORIGINES: [&str; 5] = [
    "http://localhost:1420",
    "http://127.0.0.1:1420",
    "tauri://localhost",
    "http://tauri.localhost",
    "http://localhost:47821",
];

fn cors() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(
            ORIGINES
                .iter()
                .filter_map(|o| o.parse::<HeaderValue>().ok())
                .collect::<Vec<_>>(),
        )
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE, HeaderName::from_static("x-bridge-token")])
}

/// Le routeur de la **porte réseau** (adresse Tailscale), pour les appareils
/// jumelés (`reseau.rs`).
///
// SECURITY: trois différences avec le routeur local, et chacune compte.
// - **Pas de `/contexte`** : il remet le jeton maître à qui le demande ; sur le
//   réseau, ce serait remettre la machine entière à tout le tailnet.
// - **Pas de `/sante`** : rien à dire à qui n'est pas authentifié.
// - `/ipc` n'accepte **que** des jetons d'appareil, et les sert avec le profil
//   restreint (`Capacites::appareil`) — le jeton maître y est refusé.
// L'interface est servie (c'est elle que le téléphone ouvre), avec repli sur
// `mobile.html` : sur le réseau, il n'y a que le client web.
pub fn routeur_reseau(etat: Etat, interface: Option<PathBuf>) -> Router {
    let mut routeur = Router::new()
        .route("/ipc/{commande}", post(commande_appareil))
        // La copie de la base pour le hors-ligne : seulement ici, à un appareil.
        .route(crate::instantane::ROUTE, post(crate::instantane::servir))
        // L'exécutable d'un accès : seulement par un lien signé de `lien_build`.
        .route(crate::build::ROUTE, get(crate::build::servir));
    // SECURITY: l'app Android, proposée par « Mes appareils », est servie sans
    // jeton, comme l'interface juste en dessous : elle n'en est que l'emballage
    // pour le téléphone, sans aucun secret (le jumelage se fait après, dans
    // l'app). Et seulement ici, sur le réseau privé.
    if crate::reseau::chemin_apk().is_some() {
        routeur = routeur.route(crate::reseau::ROUTE_APK, get(servir_apk));
    }
    if let Some(dossier) = interface {
        let mobile = dossier.join("mobile.html");
        routeur =
            routeur.fallback_service(ServeDir::new(dossier).fallback(ServeFile::new(mobile)));
    }
    routeur.layer(cors()).with_state(etat)
}

/// Construit le routeur. Séparé du démarrage pour être testable sans socket.
///
/// `interface` : dossier des fichiers construits de l'UI, s'il y en a un. Sans
/// lui, l'agent sert son contrat et rien d'autre — ce qui suffit à la fenêtre.
pub fn routeur(etat: Etat, interface: Option<PathBuf>) -> Router {
    let mut routeur = Router::new()
        .route("/sante", get(sante))
        .route("/contexte", get(contexte))
        .route("/ipc/{commande}", post(commande));

    if let Some(dossier) = interface {
        // Repli sur `index.html` : l'interface est une page unique, toute URL
        // inconnue doit lui revenir plutôt que de rendre un 404.
        //
        // `fallback` et non `not_found_service` : le second sert bien la page,
        // mais force le statut à 404 — le navigateur afficherait l'interface
        // tout en la déclarant absente.
        let index = dossier.join("index.html");
        routeur =
            routeur.fallback_service(ServeDir::new(dossier).fallback(ServeFile::new(index)));
    }

    routeur.layer(cors()).with_state(etat)
}

/// Donne son jeton à la page **que l'agent sert lui-même**.
///
// SECURITY: protégé par la politique d'origine du navigateur, pas par le jeton
// (qu'on ne peut pas exiger pour l'obtenir). Une page d'une autre origine peut
// émettre la requête mais pas en lire la réponse : le CORS ci-dessus n'autorise
// que nos origines. Un programme natif de la machine, lui, peut déjà lire le
// fichier de jeton — cette route ne lui apprend donc rien de neuf.
async fn contexte(State(etat): State<Etat>) -> Json<Value> {
    Json(json!({ "base": "", "jeton": etat.jeton.as_str() }))
}

/// L'APK, d'un seul tenant et jamais depuis un cache.
///
/// Chrome Android télécharge par plages d'octets, en parallèle, et reprend un
/// téléchargement interrompu. Or toutes les constructions de débogage ont la
/// même taille, et `ServeFile` ne vérifie pas `If-Range` : un téléchargement
/// repris après `npm run mobile:apk` recollait des morceaux de deux
/// constructions — taille juste, signature fausse, « le package semble ne pas
/// être valide ». Sans plages, il n'y a rien à recoller.
async fn servir_apk(mut requete: axum::extract::Request) -> Response {
    use tower::ServiceExt;
    let Some(apk) = crate::reseau::chemin_apk() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    requete.headers_mut().remove(header::RANGE);
    requete.headers_mut().remove(header::IF_RANGE);
    let Ok(reponse) = ServeFile::new(apk).oneshot(requete).await;
    let mut reponse = reponse.into_response();
    reponse.headers_mut().remove(header::ACCEPT_RANGES);
    reponse
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    reponse
}

/// Sonde de vie — **sans jeton** : elle sert à la fenêtre pour savoir si un
/// agent tourne déjà, **et s'il est à jour** (`empreinte`). `pid` lui permet
/// d'arrêter un agent périmé.
// SECURITY: l'empreinte et le pid ne révèlent rien d'exploitable — un programme
// de la machine voit déjà les processus et lit les binaires. La fenêtre ne se
// fie pas au pid seul : elle vérifie le nom de l'exécutable avant d'arrêter
// quoi que ce soit (cf. `src-tauri/src/agent.rs`).
async fn sante() -> Json<Value> {
    Json(json!({
        "service": "solo-agent",
        "version": env!("CARGO_PKG_VERSION"),
        "empreinte": crate::empreinte(),
        "pid": std::process::id(),
        "statut": "ok",
    }))
}

async fn commande(
    State(etat): State<Etat>,
    Path(commande): Path<String>,
    entetes: HeaderMap,
    // Le corps est pris brut, et non via `Json` : un extracteur typé rejetterait
    // la requête AVANT le contrôle du jeton (415 au lieu de 401). L'ordre compte
    // — on n'analyse rien tant que l'appelant n'est pas authentifié.
    corps: Bytes,
) -> Response {
    let presente = entetes
        .get(EN_TETE_JETON)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !crate::jeton::correspond(&etat.jeton, presente) {
        // SECURITY: ne dit pas si le jeton était absent, court ou faux.
        return (StatusCode::UNAUTHORIZED, "jeton invalide").into_response();
    }

    let args = if corps.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&corps) {
            Ok(v) => v,
            Err(e) => {
                return (StatusCode::BAD_REQUEST, format!("corps JSON invalide : {e}"))
                    .into_response()
            }
        }
    };
    match ipc::appeler(&etat.db, &etat.capacites, &commande, args).await {
        Ok(valeur) => (StatusCode::OK, Json(valeur)).into_response(),
        // Le front reçoit le message d'erreur tel quel, comme le faisait `invoke`.
        Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

/// `/ipc` sur la porte réseau : un jeton d'**appareil**, et le profil restreint.
/// Ce qu'une requête d'appareil peut dire en plus de la commande : que c'est un
/// **geste** de la personne (et non une lecture automatique), son libellé, et
/// le projet d'où il est fait. Sans `action`, rien n'est jamais proposé.
#[derive(serde::Deserialize, Default)]
struct Intention {
    action: Option<String>,
    projet: Option<i64>,
}

async fn commande_appareil(
    State(etat): State<Etat>,
    Path(commande): Path<String>,
    Query(intention): Query<Intention>,
    entetes: HeaderMap,
    corps: Bytes,
) -> Response {
    let presente = entetes
        .get(EN_TETE_JETON)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let appareil = match solo_core::appareil::authentifier(&etat.db, presente).await {
        Ok(Some(a)) => a,
        // SECURITY: même réponse pour un jeton absent, faux, révoqué — ou maître.
        Ok(None) => return (StatusCode::UNAUTHORIZED, "jeton invalide").into_response(),
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    // SECURITY: un appareil ne gère pas les appareils — sinon un téléphone volé
    // se fabriquerait un second jeton avant d'être révoqué.
    if ipc::RESERVEES_MACHINE.contains(&commande.as_str()) {
        return (StatusCode::FORBIDDEN, "commande réservée à la machine").into_response();
    }
    let args = if corps.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice(&corps) {
            Ok(v) => v,
            Err(e) => {
                return (StatusCode::BAD_REQUEST, format!("corps JSON invalide : {e}"))
                    .into_response()
            }
        }
    };
    // Lire le coffre : seulement ici, scellé pour la clé de cet appareil.
    if crate::lecture::COMMANDES.contains(&commande.as_str()) {
        return match crate::lecture::traiter(&etat.db, &appareil, &commande, args).await {
            Ok(valeur) => (StatusCode::OK, Json(valeur)).into_response(),
            Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        };
    }
    // Le projet que l'appareil ouvre : la liste des projets en montre l'icône.
    // Une trace, pas une condition — son échec ne refuse pas la commande.
    let projet = intention.projet.or_else(|| {
        ["projetId", "projet_id"].iter().find_map(|c| args.get(c).and_then(Value::as_i64))
    });
    if let Some(projet) = projet {
        let _ = solo_core::appareil::noter_projet(&etat.db, appareil.id, projet).await;
    }
    // SECURITY: ce qui demande le runner ou le disque n'est pas exécuté : c'est
    // **proposé**, et rien ne part tant que la machine n'a pas confirmé
    // (`security.md` §6). Seulement pour un geste déclaré (`action`) — une
    // lecture automatique (état git, terminal) ne remplit pas la file — et
    // jamais pour le coffre (`ipc::proposable`).
    if let (Some(capacite), Some(libelle)) = (ipc::proposable(&commande), intention.action) {
        let proposition = solo_core::commande_attente::Proposition {
            appareil_id: appareil.id,
            appareil: &appareil.nom,
            projet_id: intention.projet,
            commande: &commande,
            arguments: &args,
            libelle: &libelle,
            capacite,
        };
        return match solo_core::commande_attente::proposer(&etat.db, &proposition).await {
            Ok(c) => (StatusCode::ACCEPTED, Json(json!({ "en_file": c.id, "libelle": c.libelle })))
                .into_response(),
            Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        };
    }
    match ipc::appeler(&etat.db, &Capacites::appareil(), &commande, args).await {
        Ok(valeur) => (StatusCode::OK, Json(valeur)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

/// Ouvre l'écoute et sert jusqu'à l'arrêt du processus.
pub async fn servir(
    adresse: SocketAddr,
    etat: Etat,
    interface: Option<PathBuf>,
) -> anyhow::Result<()> {
    let ecoute = tokio::net::TcpListener::bind(adresse).await?;
    match &interface {
        Some(dossier) => println!("interface servie depuis {}", dossier.display()),
        None => println!("interface non trouvée — l'agent ne sert que son contrat"),
    }
    println!("solo-agent écoute sur http://{adresse}");
    axum::serve(ecoute, routeur(etat, interface)).await?;
    Ok(())
}

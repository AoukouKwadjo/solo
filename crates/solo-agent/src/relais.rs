//! Le relais du tunnel : les applications locales de la machine, ouvertes
//! depuis le téléphone.
//!
//! Un accès `http://dev.test` ou `http://localhost:8000` désigne la machine ;
//! ouvert tel quel au téléphone, il désigne le téléphone et ne mène nulle part.
//! Quand la porte Tailscale est ouverte, l'agent relaie l'application : **un
//! port par accès** sur l'adresse Tailscale, qui garde la racine de
//! l'application (Laravel, Filament, Vite buildé marchent sans préfixe).
//!
//! ```text
//! téléphone ──► 100.x:47831 ──► 127.0.0.1:80   Host: dev.test
//!               (lien signé,      (jamais ailleurs que la boucle locale)
//!                puis cookie)
//! ```
//!
//! Ce que le relais ne sait pas faire : les WebSockets (rechargement à chaud de
//! Vite, Reverb) et le HTTPS local. Une page servie par `npm run dev` charge
//! ses scripts depuis `localhost:5173` : au téléphone, il faut un `npm run build`.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, OnceLock};

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, Request, Response, StatusCode};
use axum::Router;
use hyper_util::rt::TokioIo;
use rand::RngCore;
use solo_core::projects::service::CibleLocale;
use tokio::sync::oneshot;

/// Les ports du relais : un par accès ouvert, pris dans cette plage.
pub const PORTS: std::ops::RangeInclusive<u16> = 47830..=47879;

/// Le paramètre du lien signé ; une fois lu, il devient un cookie.
pub const PARAM: &str = "solo-relais";

/// Au-delà, une réponse passe telle quelle, sans réécriture des adresses.
const TAILLE_REECRITE_MAX: usize = 32 * 1024 * 1024;

/// Ce qu'un port relaie.
struct Relais {
    cible: CibleLocale,
    secret: String,
    /// `http://100.x:47831` : ce que l'application doit écrire dans ses liens.
    origine: String,
    cookie: String,
}

struct Ouvert {
    cible: CibleLocale,
    secret: String,
    adresse: SocketAddr,
    fermer: oneshot::Sender<()>,
}

fn ouverts() -> &'static Mutex<HashMap<(i64, String), Ouvert>> {
    static OUVERTS: OnceLock<Mutex<HashMap<(i64, String), Ouvert>>> = OnceLock::new();
    OUVERTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn nouveau_secret() -> String {
    let mut octets = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut octets);
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

/// Le lien signé qui ouvre l'application au bon chemin.
fn lien(adresse: SocketAddr, chemin: &str, secret: &str) -> String {
    let (avant, ancre) = match chemin.split_once('#') {
        Some((a, f)) => (a, format!("#{f}")),
        None => (chemin, String::new()),
    };
    let sep = if avant.contains('?') { '&' } else { '?' };
    format!("http://{adresse}{avant}{sep}{PARAM}={secret}{ancre}")
}

/// Ouvre (ou retrouve) le relais de l'accès `code` du projet, écoutant sur
/// `ip`, et rend son lien signé.
///
// SECURITY: `ip` est l'adresse Tailscale de la porte réseau (jamais
// `0.0.0.0`) ; la cible a passé `cible_locale` (boucle locale seulement) ; le
// secret est neuf, 256 bits, et seul ce lien le porte. L'appelant a été
// authentifié par son jeton d'appareil avant d'arriver ici.
pub async fn ouvrir(ip: IpAddr, projet_id: i64, code: &str, cible: CibleLocale) -> anyhow::Result<String> {
    let cle = (projet_id, code.to_string());
    {
        let mut table = ouverts().lock().map_err(|_| anyhow::anyhow!("relais indisponible"))?;
        if let Some(o) = table.get(&cle) {
            if o.cible == cible && o.adresse.ip() == ip && !o.fermer.is_closed() {
                return Ok(lien(o.adresse, &cible.chemin, &o.secret));
            }
        }
        if let Some(o) = table.remove(&cle) {
            let _ = o.fermer.send(());
        }
    }

    let mut ecoute = None;
    for port in PORTS {
        if let Ok(e) = tokio::net::TcpListener::bind(SocketAddr::new(ip, port)).await {
            ecoute = Some(e);
            break;
        }
    }
    let ecoute = ecoute.ok_or_else(|| {
        anyhow::anyhow!(
            "Aucun port libre pour le relais ({}–{}) : trop d'applications ouvertes.",
            PORTS.start(),
            PORTS.end()
        )
    })?;
    let adresse = ecoute.local_addr()?;
    let secret = nouveau_secret();
    let relais = Arc::new(Relais {
        cible: cible.clone(),
        secret: secret.clone(),
        origine: format!("http://{adresse}"),
        cookie: format!("solo_relais_{}", adresse.port()),
    });
    let (fermer, ferme) = oneshot::channel::<()>();
    let routeur = Router::new().fallback(relayer).with_state(relais);
    tokio::spawn(async move {
        let servi = axum::serve(ecoute, routeur)
            .with_graceful_shutdown(async {
                let _ = ferme.await;
            })
            .await;
        if let Err(e) = servi {
            eprintln!("relais {adresse} : {e}");
        }
    });
    println!("relais ouvert : http://{adresse} → {} (projet {projet_id}, accès {code})", cible.origine);

    let l = lien(adresse, &cible.chemin, &secret);
    if let Ok(mut table) = ouverts().lock() {
        table.insert(cle, Ouvert { cible, secret, adresse, fermer });
    }
    Ok(l)
}

/// Ferme tous les relais : la porte réseau vient de se fermer (plus aucun
/// appareil, ou l'adresse Tailscale a changé).
pub fn fermer_tous() {
    if let Ok(mut table) = ouverts().lock() {
        for (_, o) in table.drain() {
            let _ = o.fermer.send(());
            println!("relais fermé ({})", o.adresse);
        }
    }
}

/// Comparaison en temps constant : la durée ne dit rien du secret.
fn egal(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn page(statut: StatusCode, texte: &str) -> Response<Body> {
    let mut r = Response::new(Body::from(format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\">\
         <body style=\"font-family:system-ui;padding:2rem;max-width:32rem\"><h1 style=\"font-size:1.2rem\">Solo</h1><p>{texte}</p>"
    )));
    *r.status_mut() = statut;
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    r
}

/// La valeur du paramètre signé dans une requête, et la requête sans lui.
fn extraire_param(requete: &str) -> (Option<String>, String) {
    let mut trouve = None;
    let reste: Vec<&str> = requete
        .split('&')
        .filter(|p| match p.split_once('=') {
            Some((k, v)) if k == PARAM => {
                trouve = Some(v.to_string());
                false
            }
            _ => !p.is_empty(),
        })
        .collect();
    (trouve, reste.join("&"))
}

fn cookie_valide(en_tetes: &HeaderMap, nom: &str, secret: &str) -> bool {
    en_tetes.get_all(header::COOKIE).iter().any(|v| {
        v.to_str().unwrap_or("").split(';').any(|c| match c.trim().split_once('=') {
            Some((k, val)) => k == nom && egal(val, secret),
            None => false,
        })
    })
}

async fn relayer(State(r): State<Arc<Relais>>, requete: Request<Body>) -> Response<Body> {
    // 1. Le lien signé : il devient un cookie, et l'adresse se nettoie.
    if let Some(q) = requete.uri().query() {
        let (param, reste) = extraire_param(q);
        if let Some(valeur) = param {
            if !egal(&valeur, &r.secret) {
                return page(StatusCode::FORBIDDEN, "Ce lien n'est plus valable. Rouvre l'application depuis Solo.");
            }
            let cible = if reste.is_empty() {
                requete.uri().path().to_string()
            } else {
                format!("{}?{reste}", requete.uri().path())
            };
            let mut rep = Response::new(Body::empty());
            *rep.status_mut() = StatusCode::SEE_OTHER;
            if let Ok(v) = HeaderValue::from_str(&cible) {
                rep.headers_mut().insert(header::LOCATION, v);
            }
            // SECURITY: HttpOnly (aucun script de l'application ne le lit),
            // SameSite=Lax, nommé par port : les cookies ne distinguent pas les
            // ports d'une même adresse.
            if let Ok(v) = HeaderValue::from_str(&format!(
                "{}={}; Path=/; HttpOnly; SameSite=Lax",
                r.cookie, r.secret
            )) {
                rep.headers_mut().insert(header::SET_COOKIE, v);
            }
            return rep;
        }
    }
    // 2. Sans le cookie, rien ne passe : un autre appareil du tailnet n'entre pas.
    if !cookie_valide(requete.headers(), &r.cookie, &r.secret) {
        return page(
            StatusCode::FORBIDDEN,
            "Ouvre cette application depuis Solo, sur un appareil jumelé : le relais n'accepte que ses liens.",
        );
    }
    match transmettre(&r, requete).await {
        Ok(rep) => rep,
        Err(e) => page(
            StatusCode::BAD_GATEWAY,
            &format!(
                "L'application ne répond pas sur la machine ({}, port {}). Lance-la depuis Lancement, puis réessaie.<br><small>{e}</small>",
                r.cible.hote, r.cible.port
            ),
        ),
    }
}

/// En-têtes propres à une connexion, qui ne se transmettent pas.
const SAUT: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

fn retirer_saut(h: &mut HeaderMap) {
    for n in SAUT {
        h.remove(*n);
    }
}

async fn transmettre(r: &Relais, requete: Request<Body>) -> anyhow::Result<Response<Body>> {
    // SECURITY: toujours la boucle locale, quel que soit le nom de l'accès.
    let flux = tokio::net::TcpStream::connect(("127.0.0.1", r.cible.port)).await?;
    let (mut envoi, connexion) = hyper::client::conn::http1::handshake(TokioIo::new(flux)).await?;
    tokio::spawn(async move {
        let _ = connexion.await;
    });

    let (mut parts, corps) = requete.into_parts();
    let chemin = parts.uri.path_and_query().map(|p| p.as_str()).unwrap_or("/").to_string();
    parts.uri = chemin.parse()?;
    let h = &mut parts.headers;
    retirer_saut(h);
    // Les réponses doivent arriver lisibles pour être réécrites.
    h.remove(header::ACCEPT_ENCODING);
    h.insert(header::HOST, HeaderValue::from_str(&r.cible.hote)?);
    // Le cookie du relais n'est pas celui de l'application.
    let cookies: Vec<String> = h
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';').map(|c| c.trim().to_string()).collect::<Vec<_>>())
        .filter(|c| !c.is_empty() && !c.starts_with(&format!("{}=", r.cookie)))
        .collect();
    h.remove(header::COOKIE);
    if !cookies.is_empty() {
        h.insert(header::COOKIE, HeaderValue::from_str(&cookies.join("; "))?);
    }
    for nom in [header::ORIGIN, header::REFERER] {
        if let Some(v) = h.get(&nom).and_then(|v| v.to_str().ok()) {
            let neuf = v.replace(&r.origine, &r.cible.origine);
            h.insert(nom, HeaderValue::from_str(&neuf)?);
        }
    }

    let reponse = envoi.send_request(Request::from_parts(parts, corps)).await?;
    let (mut parts, corps) = reponse.into_parts();
    let h = &mut parts.headers;
    retirer_saut(h);
    if let Some(v) = h.get(header::LOCATION).and_then(|v| v.to_str().ok()) {
        let neuf = reecrire(v, &r.cible, &r.origine);
        h.insert(header::LOCATION, HeaderValue::from_str(&neuf)?);
    }
    let cookies: Vec<HeaderValue> = h
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|v| HeaderValue::from_str(&sans_domaine(v)).ok())
        .collect();
    h.remove(header::SET_COOKIE);
    for c in cookies {
        h.append(header::SET_COOKIE, c);
    }

    let compresse = h.contains_key(header::CONTENT_ENCODING);
    let textuel = h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(est_textuel);
    if !textuel || compresse {
        return Ok(Response::from_parts(parts, Body::new(corps)));
    }
    let octets = axum::body::to_bytes(Body::new(corps), TAILLE_REECRITE_MAX).await?;
    let sortie = match std::str::from_utf8(&octets) {
        Ok(t) => reecrire(t, &r.cible, &r.origine).into_bytes(),
        Err(_) => octets.to_vec(),
    };
    parts.headers.insert(header::CONTENT_LENGTH, HeaderValue::from(sortie.len()));
    Ok(Response::from_parts(parts, Body::from(sortie)))
}

fn est_textuel(type_contenu: &str) -> bool {
    let t = type_contenu.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    t.starts_with("text/")
        || matches!(
            t.as_str(),
            "application/json"
                | "application/javascript"
                | "application/x-javascript"
                | "application/xml"
                | "application/xhtml+xml"
                | "application/manifest+json"
                | "application/ld+json"
                | "image/svg+xml"
        )
}

/// Les formes sous lesquelles l'application écrit sa propre adresse.
fn formes(cible: &CibleLocale) -> Vec<String> {
    let mut f = vec![cible.hote.clone()];
    if cible.port == 80 {
        f.push(format!("{}:80", cible.hote));
    } else if let Some((nom, port)) = cible.hote.rsplit_once(':') {
        // `localhost:8000` et `127.0.0.1:8000` désignent la même application.
        for autre in ["localhost", "127.0.0.1", "[::1]"] {
            if autre != nom {
                f.push(format!("{autre}:{port}"));
            }
        }
    }
    // La plus longue d'abord : `dev.test:80` avant `dev.test`, sinon il resterait `:80`.
    f.sort_by_key(|h| std::cmp::Reverse(h.len()));
    f
}

/// Remplace l'adresse locale de l'application par celle du relais, dans un lien,
/// une page, un script ou du JSON (où `/` s'échappe en `\/`).
fn reecrire(texte: &str, cible: &CibleLocale, origine: &str) -> String {
    let mut t = texte.to_string();
    let echappee = origine.replace('/', "\\/");
    for hote in formes(cible) {
        for schema in ["https", "http"] {
            t = t.replace(&format!("{schema}://{hote}"), origine);
            t = t.replace(&format!("{schema}:\\/\\/{hote}"), &echappee);
        }
    }
    t
}

/// Un cookie posé pour `Domain=dev.test` ne reviendrait jamais : le navigateur
/// ne voit que l'adresse du relais.
fn sans_domaine(cookie: &str) -> String {
    cookie
        .split(';')
        .filter(|a| !a.trim().to_ascii_lowercase().starts_with("domain="))
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;
    use solo_core::projects::service::cible_locale;

    #[test]
    fn le_lien_signe_garde_le_chemin_et_l_ancre() {
        let a: SocketAddr = "100.64.0.2:47830".parse().unwrap();
        assert_eq!(lien(a, "/", "s"), "http://100.64.0.2:47830/?solo-relais=s");
        assert_eq!(lien(a, "/admin?x=1#h", "s"), "http://100.64.0.2:47830/admin?x=1&solo-relais=s#h");
    }

    #[test]
    fn le_parametre_signe_sort_de_l_adresse() {
        assert_eq!(extraire_param("solo-relais=abc"), (Some("abc".into()), String::new()));
        assert_eq!(extraire_param("x=1&solo-relais=abc&y=2"), (Some("abc".into()), "x=1&y=2".into()));
        assert_eq!(extraire_param("x=1"), (None, "x=1".into()));
    }

    #[test]
    fn les_adresses_de_l_application_deviennent_celles_du_relais() {
        let c = cible_locale("http://dev.test").unwrap();
        let o = "http://100.64.0.2:47830";
        assert_eq!(
            reecrire("<a href=\"http://dev.test/admin\">x</a> https://dev.test:80/y", &c, o),
            "<a href=\"http://100.64.0.2:47830/admin\">x</a> http://100.64.0.2:47830/y"
        );
        assert_eq!(
            reecrire("{\"url\":\"http:\\/\\/dev.test\\/a\"}", &c, o),
            "{\"url\":\"http:\\/\\/100.64.0.2:47830\\/a\"}"
        );
        let l = cible_locale("http://localhost:8000").unwrap();
        assert_eq!(reecrire("http://127.0.0.1:8000/x http://localhost:8000", &l, o), format!("{o}/x {o}"));
        // Une autre application locale n'est pas touchée.
        assert_eq!(reecrire("http://localhost:5173/@vite", &l, o), "http://localhost:5173/@vite");
    }

    #[test]
    fn le_cookie_perd_son_domaine_et_le_secret_se_compare_en_entier() {
        assert_eq!(sans_domaine("s=1; Path=/; Domain=dev.test; HttpOnly"), "s=1; Path=/; HttpOnly");
        assert!(egal("abc", "abc"));
        assert!(!egal("abc", "abd"));
        assert!(!egal("abc", "ab"));
    }
}

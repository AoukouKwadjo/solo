//! Le relais du tunnel : une application locale de la machine, ouverte depuis le
//! téléphone. Rien ne passe sans le lien signé ; avec lui, l'application reçoit
//! son propre nom d'hôte et ses liens reviennent vers le relais. Et seules les
//! adresses locales **déclarées** peuvent l'être.

use std::net::{IpAddr, Ipv4Addr};

use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use solo_agent::capacites::Capacites;
use solo_agent::{ipc, relais};
use solo_core::projects::service::cible_locale;

/// Une requête HTTP/1.1 écrite à la main : le client voit exactement ce que
/// verrait le navigateur du téléphone, sans suivre les redirections.
async fn obtenir(port: u16, chemin: &str, cookie: Option<&str>) -> (u16, String, String) {
    let mut flux = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let cookie = cookie.map(|c| format!("Cookie: {c}\r\n")).unwrap_or_default();
    let requete = format!(
        "GET {chemin} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept-Encoding: gzip\r\n{cookie}Connection: close\r\n\r\n"
    );
    flux.write_all(requete.as_bytes()).await.unwrap();
    let mut tout = Vec::new();
    flux.read_to_end(&mut tout).await.unwrap();
    let texte = String::from_utf8_lossy(&tout).to_string();
    let (tete, corps) = texte.split_once("\r\n\r\n").unwrap_or((&texte, ""));
    let statut = tete.split(' ').nth(1).unwrap().parse().unwrap();
    (statut, tete.to_string(), corps.to_string())
}

fn en_tete<'a>(tete: &'a str, nom: &str) -> Vec<&'a str> {
    tete.lines()
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case(nom))
        .map(|(_, v)| v.trim())
        .collect()
}

/// L'application « locale » : elle écrit sa propre adresse partout.
async fn application() -> u16 {
    let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = ecoute.local_addr().unwrap().port();
    let moi = format!("http://localhost:{port}");
    let page = {
        let moi = moi.clone();
        move |h: HeaderMap| async move {
            let hote = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            let gzip = h.contains_key(header::ACCEPT_ENCODING);
            Html(format!(
                "<p>hote={hote}</p><p>cookie={cookie}</p><p>gzip={gzip}</p><a href=\"{moi}/admin\">admin</a><script>var u=\"{}\\/api\";</script>",
                moi.replace('/', "\\/")
            ))
        }
    };
    let redirige = move || async move {
        let mut r: Response = StatusCode::FOUND.into_response();
        r.headers_mut().insert(header::LOCATION, format!("{moi}/connexion").parse().unwrap());
        r.headers_mut()
            .insert(header::SET_COOKIE, "session=abc; Path=/; Domain=localhost; HttpOnly".parse().unwrap());
        r
    };
    let app = Router::new().route("/", get(page.clone())).route("/admin", get(page)).route("/sortie", get(redirige));
    tokio::spawn(async move {
        axum::serve(ecoute, app).await.unwrap();
    });
    port
}

#[tokio::test]
async fn rien_ne_passe_sans_le_lien_et_l_application_se_croit_chez_elle() {
    let port_app = application().await;
    let cible = cible_locale(&format!("http://localhost:{port_app}/admin")).unwrap();
    let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let lien = relais::ouvrir(ip, 1, "app", cible.clone()).await.unwrap();
    let (base, secret) = lien.split_once("/admin?solo-relais=").unwrap();
    let port: u16 = base.rsplit(':').next().unwrap().parse().unwrap();
    assert!(relais::PORTS.contains(&port), "{lien}");

    // Rouvrir le même accès rend le même lien : un seul port par accès.
    assert_eq!(relais::ouvrir(ip, 1, "app", cible).await.unwrap(), lien);

    // Sans le lien : refusé, et l'application n'a rien vu.
    let (statut, _, corps) = obtenir(port, "/admin", None).await;
    assert_eq!(statut, 403, "{corps}");
    assert!(!corps.contains("hote="));
    let (statut, _, _) = obtenir(port, "/admin?solo-relais=faux", None).await;
    assert_eq!(statut, 403);
    let (statut, _, _) = obtenir(port, "/", Some(&format!("solo_relais_{port}=faux"))).await;
    assert_eq!(statut, 403);

    // Le lien : un cookie, et l'adresse se nettoie.
    let (statut, tete, _) = obtenir(port, &format!("/admin?x=1&solo-relais={secret}"), None).await;
    assert_eq!(statut, 303);
    assert_eq!(en_tete(&tete, "location"), vec!["/admin?x=1"]);
    let pose = en_tete(&tete, "set-cookie").join(" ");
    assert!(pose.contains(&format!("solo_relais_{port}={secret}")) && pose.contains("HttpOnly"), "{pose}");

    // Avec le cookie : l'application reçoit son nom, pas celui du relais, ni le
    // cookie du relais, ni de compression (ses pages doivent être réécrites).
    let cookie = format!("solo_relais_{port}={secret}; theme=sombre");
    let (statut, _, corps) = obtenir(port, "/admin", Some(&cookie)).await;
    assert_eq!(statut, 200, "{corps}");
    assert!(corps.contains(&format!("hote=localhost:{port_app}")), "{corps}");
    assert!(corps.contains("cookie=theme=sombre"), "{corps}");
    assert!(corps.contains("gzip=false"), "{corps}");
    // Ses liens reviennent vers le relais, y compris échappés en JSON.
    assert!(corps.contains(&format!("href=\"{base}/admin\"")), "{corps}");
    assert!(corps.contains(&format!("{}\\/api", base.replace('/', "\\/"))), "{corps}");
    assert!(!corps.contains(&format!("localhost:{port_app}/admin")), "{corps}");

    // Une redirection et un cookie de l'application suivent le relais.
    let (statut, tete, _) = obtenir(port, "/sortie", Some(&cookie)).await;
    assert_eq!(statut, 302);
    assert_eq!(en_tete(&tete, "location"), vec![format!("{base}/connexion")]);
    let pose = en_tete(&tete, "set-cookie").join(" ");
    assert!(pose.contains("session=abc") && !pose.to_lowercase().contains("domain="), "{pose}");

    // Fermer la porte ferme le relais.
    relais::fermer_tous();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_err());
}

#[tokio::test]
async fn l_application_arretee_le_dit() {
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let libre = ecoute.local_addr().unwrap().port();
    drop(ecoute);
    let cible = cible_locale(&format!("http://localhost:{libre}")).unwrap();
    let lien = relais::ouvrir(IpAddr::V4(Ipv4Addr::LOCALHOST), 2, "arretee", cible).await.unwrap();
    let (base, secret) = lien.split_once("/?solo-relais=").unwrap();
    let port: u16 = base.rsplit(':').next().unwrap().parse().unwrap();
    let (statut, _, corps) = obtenir(port, "/", Some(&format!("solo_relais_{port}={secret}"))).await;
    assert_eq!(statut, 502);
    assert!(corps.contains("Lancement"), "{corps}");
}

#[tokio::test]
async fn seul_un_acces_local_declare_se_relaie() {
    let db = solo_core::db::connect_test().await;
    let dossier = std::env::temp_dir().join(format!(
        "solo_relais_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(&dossier).unwrap();
    let machine = Capacites::machine();
    let p = ipc::appeler(
        &db,
        &machine,
        "creer_projet",
        json!({ "nouveau": { "nom": "Relais", "chemin": dossier.to_string_lossy(), "type_projet": null, "description": null } }),
    )
    .await
    .unwrap()["id"]
        .as_i64()
        .unwrap();
    for (code, adresse) in [("site-local", "http://relais.test"), ("site-en-ligne", "https://relais.example.com")] {
        ipc::appeler(
            &db,
            &machine,
            "ajouter_acces",
            json!({ "projetId": p, "acces": { "code": code, "nom": code, "genre": "web", "adresse": adresse } }),
        )
        .await
        .unwrap();
    }
    let appareil = Capacites::appareil();
    let ouvrir = |acces: &str| json!({ "projetId": p, "acces": acces });

    let e = ipc::appeler(&db, &appareil, "ouvrir_relais", ouvrir("site-en-ligne")).await.unwrap_err();
    assert!(e.to_string().contains("directement"), "{e}");
    let e = ipc::appeler(&db, &appareil, "ouvrir_relais", ouvrir("inconnu")).await.unwrap_err();
    assert!(e.to_string().contains("introuvable"), "{e}");
    // Aucun appareil jumelé dans ce test : la porte est fermée, rien ne s'ouvre.
    let e = ipc::appeler(&db, &appareil, "ouvrir_relais", ouvrir("site-local")).await.unwrap_err();
    assert!(e.to_string().contains("tunnel est fermé"), "{e}");
}

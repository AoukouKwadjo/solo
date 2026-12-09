//! L'exécutable d'un accès livré en build : seul un fichier **déclaré**, dans
//! le dossier du projet et d'extension d'exécutable, peut être servi, et
//! seulement par un lien signé de courte durée.

use axum::routing::get;
use axum::Router;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use solo_agent::build;
use solo_agent::capacites::Capacites;
use solo_agent::ipc;

async fn obtenir(port: u16, chemin: &str) -> (u16, String, Vec<u8>) {
    let mut flux = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let requete = format!(
        "GET {chemin} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nRange: bytes=0-3\r\nConnection: close\r\n\r\n"
    );
    flux.write_all(requete.as_bytes()).await.unwrap();
    let mut tout = Vec::new();
    flux.read_to_end(&mut tout).await.unwrap();
    let fin = tout.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let tete = String::from_utf8_lossy(&tout[..fin]).to_string();
    let statut = tete.split(' ').nth(1).unwrap().parse().unwrap();
    (statut, tete, tout[fin + 4..].to_vec())
}

#[tokio::test]
async fn seul_un_executable_declare_du_projet_se_sert_par_un_lien_signe() {
    let db = solo_core::db::connect_test().await;
    let dossier = std::env::temp_dir().join(format!(
        "solo_build_{}_{}",
        std::process::id(),
        solo_core::identite::nouvel_uid()
    ));
    std::fs::create_dir_all(dossier.join(".solo")).unwrap();
    std::fs::create_dir_all(dossier.join("sortie")).unwrap();
    std::fs::write(dossier.join(".env"), "DB_PASSWORD=secret").unwrap();
    let octets: Vec<u8> = (0..=255u8).cycle().take(100_000).collect();
    std::fs::write(dossier.join("sortie/app-release.apk"), &octets).unwrap();
    std::fs::write(
        dossier.join(".solo/acces.md"),
        r#"---
titre: Accès
---

::: acces
---
code: android
nom: App Android
genre: android
build: sortie/app-release.apk
version: "1.2.0"
---
:::

::: acces
---
code: pas-construit
nom: Bureau
genre: bureau
build: sortie/setup.exe
---
:::

::: acces
---
code: dehors
nom: Dehors
genre: android
build: ../autre.apk
---
:::

::: acces
---
code: env
nom: Le .env
genre: autre
build: .env
---
:::

::: acces
---
code: store
nom: Sur le store
genre: android
build: https://play.google.com/store/apps/details?id=exemple
---
:::

::: acces
---
code: release
nom: Publié en release
genre: android
build: https://github.com/exemple/relais/releases/download/v1.2.0/relais-1.2.0.apk
fichier: sortie/app-release.apk
version: "1.2.0"
---
:::

::: acces
---
code: site
nom: Site
genre: web
adresse: https://exemple.fr
---
:::
"#,
    )
    .unwrap();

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
    ipc::appeler(&db, &machine, "ingerer_categorie_connaissance", json!({ "projetId": p, "categorie": "acces" }))
        .await
        .unwrap();

    let appareil = Capacites::appareil();
    let lien = |acces: &str| json!({ "projetId": p, "acces": acces });
    let refus = |e: solo_core::error::AppError| e.to_string();

    let e = refus(ipc::appeler(&db, &appareil, "lien_build", lien("site")).await.unwrap_err());
    assert!(e.contains("ne déclare pas d'exécutable"), "{e}");
    // Une adresse externe (store, release) s'ouvre directement : l'agent ne sert
    // que les fichiers du projet.
    let e = refus(ipc::appeler(&db, &appareil, "lien_build", lien("store")).await.unwrap_err());
    assert!(e.contains("n'est pas un exécutable du projet"), "{e}");
    for code in ["dehors", "env"] {
        let e = refus(ipc::appeler(&db, &appareil, "lien_build", lien(code)).await.unwrap_err());
        assert!(e.contains("n'est pas un exécutable du projet"), "{code} : {e}");
    }
    let e = refus(ipc::appeler(&db, &appareil, "lien_build", lien("pas-construit")).await.unwrap_err());
    assert!(e.contains("n'existe pas encore"), "{e}");
    // Aucun appareil jumelé dans ce test : la porte est fermée.
    let e = refus(ipc::appeler(&db, &appareil, "lien_build", lien("android")).await.unwrap_err());
    assert!(e.contains("tunnel est fermé"), "{e}");
    // Lancer est un geste de la machine : l'appareil ne le fait pas.
    assert!(ipc::appeler(&db, &appareil, "lancer_build", lien("android")).await.is_err());

    // Le lien sert le fichier entier, sous le nom du projet et de sa version.
    let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let porte = ecoute.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(ecoute, Router::new().route(build::ROUTE, get(build::servir))).await.unwrap();
    });
    let projet = solo_core::projects::service::obtenir_projet(&db, p).await.unwrap().unwrap();
    let declare = solo_core::projects::service::build_acces(&db, p, "android").await.unwrap();
    let exe = build::executable(&projet.chemin, &projet.nom, "android", declare).unwrap();
    assert_eq!(exe.nom, "Relais-1.2.0.apk");
    assert_eq!(exe.taille, octets.len() as u64);
    // Publié en release et construit ici : la machine lance son fichier.
    let declare = solo_core::projects::service::build_acces(&db, p, "release").await.unwrap();
    assert_eq!(declare.as_ref().map(|d| d.chemin.as_str()), Some("sortie/app-release.apk"));
    let local = build::executable(&projet.chemin, &projet.nom, "release", declare).unwrap();
    assert_eq!(local.taille, octets.len() as u64);
    let url = build::lien(porte, &exe);
    let chemin = url.strip_prefix(&format!("http://{porte}")).unwrap().to_string();

    let (statut, tete, corps) = obtenir(porte.port(), &chemin).await;
    assert_eq!(statut, 200, "{tete}");
    assert_eq!(corps, octets, "servi d'un seul tenant, malgré la demande de plage");
    let tete = tete.to_lowercase();
    assert!(tete.contains("attachment; filename=\"relais-1.2.0.apk\""), "{tete}");
    assert!(tete.contains("application/vnd.android.package-archive"), "{tete}");
    assert!(!tete.contains("accept-ranges"), "{tete}");

    let (statut, _, _) = obtenir(porte.port(), "/build/faux").await;
    assert_eq!(statut, 404);
    // La porte fermée, le lien ne mène plus nulle part.
    build::oublier_tous();
    let (statut, _, _) = obtenir(porte.port(), &chemin).await;
    assert_eq!(statut, 404);
}

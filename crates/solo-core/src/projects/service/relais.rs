//! Le relais vers une application locale : ce qui peut l'être, et où le
//! trouver.
//!
//! Un accès `http://localhost:8000` ou `http://dev.test` ne sert à rien sur le
//! téléphone : ces noms désignent le téléphone lui-même. Quand le tunnel
//! Tailscale est ouvert, l'agent relaie ces applications (un port par accès,
//! `solo-agent/src/relais.rs`). Ce module, pur, dit **lesquelles** : seulement
//! une adresse locale, déclarée dans `.solo/acces.md`.

use crate::db::Db;
use crate::error::AppResult;

/// Une application locale joignable par le relais.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CibleLocale {
    /// L'en-tête `Host` attendu par l'application (`dev.test`, `localhost:8000`) :
    /// les hôtes virtuels de Laragon choisissent le site par lui.
    pub hote: String,
    /// Le port de la machine où se connecter, toujours sur la boucle locale.
    pub port: u16,
    /// L'origine telle que l'application l'écrit dans ses liens
    /// (`http://dev.test`), que le relais remplace par la sienne.
    pub origine: String,
    /// Le chemin de l'accès (`/workspace`), ouvert d'emblée.
    pub chemin: String,
}

/// L'application locale désignée par `adresse`, si elle peut être relayée.
///
// SECURITY: le relais ne doit jamais devenir une porte vers ailleurs. Ne passent
// que `http://` vers la boucle locale (`localhost`, `127.0.0.1`, `[::1]`) ou un
// nom local (`*.localhost`, `*.test`, résolus par Laragon sur la machine) — et
// le relais se connecte **toujours** à `127.0.0.1`, sans résolution DNS : une
// adresse déclarée ne peut pas faire sortir une requête de la machine.
pub fn cible_locale(adresse: &str) -> Option<CibleLocale> {
    let reste = adresse.trim();
    let reste = reste
        .strip_prefix("http://")
        .or_else(|| reste.strip_prefix("HTTP://"))?;
    let (autorite, chemin) = match reste.find(['/', '?', '#']) {
        Some(i) => (&reste[..i], &reste[i..]),
        None => (reste, ""),
    };
    // Un identifiant dans l'adresse n'a rien à faire là, et cacherait l'hôte.
    if autorite.contains('@') || autorite.is_empty() {
        return None;
    }
    let (nom, port) = if let Some(v6) = autorite.strip_prefix('[') {
        let (h, apres) = v6.split_once(']')?;
        let port = match apres.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None if apres.is_empty() => 80,
            None => return None,
        };
        (format!("[{h}]"), port)
    } else {
        match autorite.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse().ok()?),
            None => (autorite.to_string(), 80),
        }
    };
    let nom = nom.to_ascii_lowercase();
    let local = matches!(nom.as_str(), "localhost" | "127.0.0.1" | "[::1]")
        || ((nom.ends_with(".localhost") || nom.ends_with(".test"))
            && nom
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'));
    if !local || port == 0 {
        return None;
    }
    let hote = if port == 80 { nom } else { format!("{nom}:{port}") };
    let chemin = if chemin.starts_with('/') {
        chemin.to_string()
    } else {
        format!("/{chemin}")
    };
    Some(CibleLocale {
        origine: format!("http://{hote}"),
        hote,
        port,
        chemin,
    })
}

/// L'adresse déclarée de l'accès `code` du projet, telle que `.solo/acces.md`
/// la porte (`adresse`, ou `url`).
pub async fn adresse_acces(db: &Db, projet_id: i64, code: &str) -> AppResult<Option<String>> {
    let ligne: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT json_extract(e.valeur, '$.props.adresse'), json_extract(e.valeur, '$.props.url') \
         FROM element_connaissance e JOIN type_connaissance t ON t.id = e.type_id \
         WHERE t.code = 'acces' AND e.projet_id = ? AND json_valid(e.valeur) \
           AND (json_extract(e.valeur, '$.props.code') = ? OR e.cle = ?) \
         ORDER BY e.id LIMIT 1",
    )
    .bind(projet_id)
    .bind(code)
    .bind(code)
    .fetch_optional(db)
    .await?;
    Ok(ligne.and_then(|(a, u)| {
        a.or(u)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_adresses_locales_passent_avec_leur_hote() {
        let c = cible_locale("http://dev.test/workspace").unwrap();
        assert_eq!((c.hote.as_str(), c.port, c.chemin.as_str()), ("dev.test", 80, "/workspace"));
        assert_eq!(c.origine, "http://dev.test");
        let c = cible_locale("http://localhost:8000").unwrap();
        assert_eq!((c.hote.as_str(), c.port, c.chemin.as_str()), ("localhost:8000", 8000, "/"));
        assert_eq!(cible_locale("http://127.0.0.1:8000/admin").unwrap().port, 8000);
        assert_eq!(cible_locale("http://[::1]:5173").unwrap().hote, "[::1]:5173");
        assert_eq!(cible_locale("http://pos.rms.test:8080").unwrap().hote, "pos.rms.test:8080");
        assert_eq!(cible_locale("http://app.localhost").unwrap().port, 80);
    }

    #[test]
    fn rien_ne_sort_de_la_machine() {
        for a in [
            "https://dev.test",           // TLS : pas relayé
            "http://example.com",         // Internet
            "http://192.168.1.10:8000",   // le réseau local n'est pas la machine
            "http://10.0.0.5",
            "http://100.64.0.1:47821",    // une autre machine du tailnet
            "http://moi:pass@localhost",  // identifiant dans l'adresse
            "http://localhost.evil.com",
            "http://dev.test.evil.com",
            "ftp://localhost",
            "127.0.0.1:3306",             // pas une adresse web
            "http://localhost:0",
            "http://localhost:99999",
            "http://dev_test.test",
        ] {
            assert_eq!(cible_locale(a), None, "{a}");
        }
    }
}

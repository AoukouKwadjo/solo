# Solo

Le poste de pilotage d'un développeur qui mène plusieurs projets seul : il sait
où chacun en est, lance ses outils, tient la connaissance de chaque projet à
jour dans `.solo/` et délègue à Claude Code ce qui demande de l'intelligence.
Solo n'embarque pas d'IA : son tri est déterministe.

- **Bureau** : Windows (Tauri 2 + React 19), avec un agent Rust qui possède les
  données (SQLite) et sert l'interface.
- **Téléphone** : Android (Tauri 2 mobile), jumelé par QR code, joint la machine
  par Tailscale.

## Télécharger

Les versions publiées sont dans les
[releases](https://github.com/AoukouKwadjo/solo/releases) : installateur
Windows et APK Android.

## Construire

```sh
npm install
npm run tauri dev     # développement
npm run bundle        # installateur Windows, agent compris
cargo test            # tests Rust
```

L'architecture en une phrase : `crates/solo-core` (le cœur, sans accès système),
`crates/solo-agent` (le serveur, propriétaire des données), `src-tauri` (la
fenêtre), `src-mobile` (l'app du téléphone), `src/` (l'interface React).

## Licence

Solo est distribué sous la [licence Apache 2.0](LICENSE). Les contributions
sont les bienvenues ; sauf mention contraire, une contribution proposée est
placée sous la même licence (article 5).

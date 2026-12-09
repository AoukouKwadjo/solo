Écris ou mets à jour les **scripts** du projet dans `.solo/script/`. Commande
**atomique** ; elle alimente l'onglet **Projet › Lancement** (bouton « Lancer »,
cartes de séquences et section **Scaffold**).

Deux choses **distinctes**, toutes deux en `commandes` avec `check` optionnel
(pré-check de ressource : la commande n'est lancée que si le check est KO) :

1. **Lancer l'app existante** — `script/lancement.md` (et `build.md`, `test.md`
   si utiles). « Lancer » exécute dans l'ordre les commandes `auto: true`.
2. **Le scaffold : créer un projet du même type** — `script/scaffold.md` :
   outils requis vérifiés, puis la création, les dossiers, les dépendances, la
   configuration et la base (en ligne de commande, jamais en pilotant une
   application graphique). Si un ancien `script/cli.md` existe, reprends son
   contenu dans `scaffold.md` et **supprime `cli.md`** (c'est l'ancien nom).

```yaml
---
commandes:
  - code: bd
    label: Base de données
    check: { cmd: "mysqladmin ping", attendu: "alive" }   # déjà active ? on saute
    cmd: "C:/laragon/laragon.exe start"
    auto: true
    ordre: 1
  - { code: serveur, label: Serveur, cmd: "php artisan serve", auto: true, ordre: 2 }
  - { code: open, label: Ouvrir l'app, cmd: "start http://localhost:8000", auto: true, ordre: 3 }
---
```

**La personne ajoute aussi des scripts depuis Solo** (« + Script », au bureau
ou au téléphone) : un nouveau `script/<nom>.md`, ou des commandes ajoutées **à
la fin** de `commandes`, chacune avec un `code` unique et l'`ordre` suivant.
Relis le fichier juste avant de l'écrire, garde ces commandes et leur `code`
(corrige-les si le projet les contredit, et dis-le), et ajoute les tiennes à
la suite plutôt que de renuméroter.

## Le scaffold se lit, il ne se devine pas

Solo affiche le scaffold comme une **section à part** : ce qui est créé, où, et
pourquoi, avec une couleur par nature d'étape. Chaque étape de `scaffold.md`
déclare donc, en plus des champs de commande :

| Champ | Contenu |
|---|---|
| `type` | `outil` (prérequis du poste) · `projet` · `dossier` · `dependance` · `config` · `base` |
| `cree` | ce qui apparaît : `plateforme/`, `base « pife »`, `.env`, les paquets… |
| `ou` | où, relatif à la racine du projet (`plateforme/`), ou hors du projet (`poste de travail`, `serveur de base de données`) |
| `pourquoi` | une phrase : à quoi sert ce qui est créé, ou pourquoi ce choix |

```yaml
---
commandes:
  - code: php
    label: PHP 8.3 ou plus
    type: outil
    ou: poste de travail
    pourquoi: "Laravel 12 exige PHP 8.2 ; pdo_pgsql pour PostgreSQL"
    check: { cmd: "php -v", attendu: "PHP 8" }
    cmd: "echo Installe PHP 8.3+ avec pdo_pgsql"
    ordre: 1
  - code: creer
    label: Créer la plateforme
    type: projet
    cree: "plateforme/ (Laravel + Vue)"
    ou: "racine du projet"
    pourquoi: "L'application web, séparée de l'agent Go"
    cmd: "laravel new plateforme --vue --pest --npm --no-interaction"
    ordre: 2
  - code: deps
    label: Dépendances PHP
    type: dependance
    cree: "predis, laravel-webhook-server"
    ou: "plateforme/"
    pourquoi: "Redis sans l'extension PHP ; webhooks sortants signés"
    cmd: "composer require predis/predis spatie/laravel-webhook-server"
    cwd: "plateforme"
    ordre: 3
---
```

Ces quatre champs sont facultatifs : sans eux, Solo lit la forme de la commande
et l'affiche en italique, comme une déduction. Déclare-les : le `pourquoi`, lui,
ne se déduit jamais.

Le format complet des commandes (`code`, `label`, `check`, `cmd`, `cwd`, `auto`,
`ordre`) est dans `.claude/design/solo-contract.md` §3 « Scripts ».

Pars de ce qui marche **réellement** : `package.json`, `composer.json`,
`Cargo.toml`, `Makefile`, `docker-compose`, README. Vérifie chaque commande avant
de l'écrire (une commande qui n'existe pas fait échouer le bouton « Lancer »).
Aucun secret en clair (→ `/solo-secrets`). Ne touche qu'à `.solo/script/`.

Précision éventuelle (lancement, build, test, scaffold) : $ARGUMENTS

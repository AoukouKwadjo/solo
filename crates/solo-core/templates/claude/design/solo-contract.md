# Contrat `.solo/` — connaissance du projet pour Solo

Ce projet est piloté par **Solo**. Sa connaissance structurée vit dans le dossier
**`.solo/`** à la racine : Solo l'ingère pour afficher, lancer et suivre le projet.
Ta mission (en plus de coder) : **garder `.solo/` à jour** au format ci-dessous.

> `.claude/` = ton contexte de travail ; `.solo/` = la donnée que Solo lit. Ne
> mets **jamais** de secret en clair (token, mot de passe) : ils vont au vault de Solo.

## 1. Où écrire — arborescence `.solo/`

```
.solo/
  fiche.md                 analyse fonctionnelle (sans tâches)
  secrets.md               identifiants → chiffrés au vault à l'ingestion (auto)
  acces.md                 les portes vers l'app et ses données (site, mobile, API, BD…)
  git/        infos.md · branchs.md · request.md · ci-cd.md · graphes.svg
  db/         db.md · migration.md · backup/<date>.md
  script/     lancement.md · build.md · test.md · scaffold.md
  architecture/  dossier.md · routage.md · serveur.md
  stack/      technologie.md · architecture.md
  activite/   <date>.md     (date AAAA-MM-JJ : sprint, tâches, kanban, gantt)
  audit/      <horodatage>.md  (AAAA-MM-JJ_HHMM : treemaps sécurité/fiabilité…)
  test/       <nom>.md      (scénarios : workflow complet en couloirs / BPMN)
  personas/   <corpus>.md   (personas issus d'une collecte terrain — /solo-personas)
  diagramme/  cas-utilisation/<wf>.md · mct/<principe>.md · sequence/<wf>.md · mcd/<nom>.md
  notes/      <code>.md     (notes de la personne, écrites dans Solo — lis-les, réponds-y)
  assets/     icône, captures, svg (référencés, pas du texte)
```

- Le **chemin du fichier porte le sens** (`stack/technologie.md` = la stack).
- Fichiers ingérés : `.md` et `.svg`. Ré-écrire un fichier le **remplace** (pas de doublon).

## 2. Comment écrire — format d'un fichier

- **Front-matter YAML** optionnel en tête (`---…---`) = données du fichier.
- **Corps** = markdown, pouvant contenir des **blocs** :

```md
::: <type>
---
<props YAML>      # optionnel, en 1re position ; toute donnée structurée va ici
---
<corps markdown>  # optionnel
:::
```

## 3. Blocs utiles

> Chaque grande catégorie présente (`stack`, `db`, `architecture`, `script`,
> `git`, `activite`) devient un **onglet** de la fiche projet dans Solo.

| Fichier | À mettre |
|---|---|
| `fiche.md` | la **vitrine** du projet, décomposée (cf. `/solo-fiche`) : front-matter `description`/`promesse`/`etat`/`categorie` (méta projet) + **un bloc typé par partie** : `titre`, `probleme` (puces = douleurs), `public` (`cibles`), `perimetre` (`dans`/`hors`), `tableau` des modules (Module · Rôle · État), `diagramme` (Mermaid), `decision` (un par décision, titrée). Chaque synchronisation qui change le fichier en garde une **version** |
| `secrets.md` | front-matter `secrets: [{cle, libelle, valeur}]` → **chiffrés au vault** à l'ingestion (valeur effacée du fichier) |
| `acces.md` | un bloc `::: acces` par porte (`code`, `nom`, `genre` web·android·ios·bureau·api·bd·admin·ssh·stockage·autre, `environnement`, `adresse`, `champs` dont l'identifiant de connexion, `secrets: [CLÉS]`, et pour une app livrée en build `build` (chemin du fichier produit ou adresse : release, store — une release git de préférence, joignable machine éteinte) + `fichier` (le même build construit dans le projet, que la machine lance) + `version` + `source`) — **jamais de valeur secrète** ; un accès n'est pas un script (cf. `/solo-acces`) |
| `stack/technologie.md` | front-matter `couches` (graphe à logos) + `tableau` de versions |
| `script/lancement.md` (·`build`·`test`) | `commandes` — **lancer l'app** (séquence + `check`) |
| `script/scaffold.md` | `commandes` — **créer un projet du même type**, chaque étape avec `type`/`cree`/`ou`/`pourquoi` (section « Scaffold ») |
| `db/db.md` | front-matter connexion (`base`, `host`…) + bloc `dictionnaire` |
| `architecture/dossier.md` | bloc `arborescence` (dossiers **et** fichiers, repliable) |
| `architecture/routage.md` | bloc `sitemap` — plan de navigation (haut→bas) |
| `stack/architecture.md` | bloc `sitemap` `direction: lr` — composants (gauche→droite) |
| `activite/<date>.md` | `titre`, `analyse`, `sprint`, `kanban`, `gantt` |
| `personas/<corpus>.md` | markdown au plan fixe : sections `##`, fiches `P<n> — Nom, rôle · preuve X` (cf. `/solo-personas`) |
| `diagramme/cas-utilisation/<wf>.md` | front-matter `workflow:` + bloc `cas-utilisation` (`systeme`, `acteurs`, `cas`) |
| `diagramme/mct/<principe>.md` | front-matter `source:` + bloc `mct` (`evenements`, `operations`) |
| `diagramme/sequence/<wf>.md` | front-matter `workflow:` + bloc `sequence` (`participants`, `messages`) |
| `diagramme/mcd/<nom>.md` | front-matter `source: db` + bloc `mcd` (`entites`, `associations`) |

> **Personas et diagrammes existent avant leurs commandes.** Solo trouve un rapport de
> personas déjà présent (`reports/*persona*.md`) et le lit tel quel ; il **dérive** chaque
> diagramme des workflows, des actions retenues et de `db/db.md`. Un fichier dédié ne sert
> qu'à décider ce que la dérivation ne sait pas — et remplace le dérivé de sa source.
| `audit/<date>.md` | plusieurs blocs `treemap` (sécurité, fiabilité, fonctionnel…) |
| `test/<nom>.md` | bloc `swimlane` (workflow complet du test, en couloirs/BPMN) |

**Graphe des technologies** (`stack/technologie.md`) :
```yaml
---
couches:
  - nom: Frontend
    couleur: "#6366f1"
    technos:
      - nom: React
        logo: /react.png      # asset de public/ côté Solo
        libs: [Zustand, Tailwind]
---
```

**Scripts** — deux choses **bien distinctes**, toutes deux en `commandes` avec
`check` optionnel (= **pré-check de ressource** : on n'exécute la commande que si
la ressource ne répond **pas déjà**) :

**1. Séquence de lancement** (`script/lancement.md`, `build.md`, `test.md`…) —
enchaîne le **démarrage de l'app existante** : vérifie chaque ressource, l'active
si besoin, puis ouvre les outils/URL. Solo affiche **une card par fichier** avec
« Lancer la séquence » (exécute les `auto: true` dans l'ordre) + un bouton par
commande clé. Exemple (Angular + Spring Boot) :
```yaml
---
commandes:
  - code: laragon
    label: Serveur (Laragon)
    check: { cmd: "...ping", attendu: "alive" }   # déjà actif ? on saute
    cmd: "C:/laragon/laragon.exe start"
    auto: true
    ordre: 1
  - { code: vscode, label: VS Code, cmd: "code .", auto: true, ordre: 2 }
  - { code: front, label: Angular (dev), cmd: "npm run start", auto: true, ordre: 3 }
  - code: api
    label: API Spring
    check: { cmd: "curl -s localhost:8080/actuator/health", attendu: "UP" }
    cmd: "..."                # démarre l'API seulement si le health est KO
    auto: true
    ordre: 4
  - { code: open, label: Ouvrir l'app, cmd: "start http://localhost:4200", auto: true, ordre: 5 }
---
```

**2. Scaffold** (`script/scaffold.md`, ex-`cli.md`) — les **commandes +
vérifications pour CRÉER un nouveau projet du même type** (≠ lancer l'app
existante !). Pré-checks des prérequis (toolchain), puis création / dossiers /
dépendances / configuration / base. Solo l'affiche dans sa **section
« Scaffold »** : chaque étape déclare `type` (`outil` · `projet` · `dossier` ·
`dependance` · `config` · `base`), `cree` (ce qui apparaît), `ou` (où) et
`pourquoi` — détails et exemple dans `/solo-lancement`.
```yaml
---
commandes:
  - code: outil
    label: Toolchain présent
    type: outil
    ou: poste de travail
    check: { cmd: "node --version", attendu: "v" }
    cmd: "echo installe l'outil requis…"   # lancé seulement si le check est KO
    ordre: 1
  - { code: creer, label: Créer le projet, type: projet, cree: "mon-app/", pourquoi: "…", cmd: "npx create-... mon-app", ordre: 2 }
  - { code: install, label: Dépendances, type: dependance, ou: "mon-app/", cmd: "npm install", cwd: "mon-app", ordre: 3 }
---
```

**Base de données** (`db/db.md`) — Solo affiche 2 colonnes : la connaissance (à
gauche) et un **audit temps réel** de la base (à droite, lecture seule, non
persisté). Renseigne la **connexion** en front-matter et le **dictionnaire
documenté** ; Solo marque les différences (colonnes en plus/en moins/modifiées) :
```yaml
---
base: ma_base              # requis pour l'audit ; host/port/user/password si distant
host: 127.0.0.1
---
```
```md
::: dictionnaire
---
colonnes:
  - { table: users, colonne: id, type: bigint, cle: PRI }
  - { table: users, colonne: email, type: "varchar(255)" }
---
:::
```
> ⚠️ Pas de secret en clair à terme : les identifiants iront au **vault** de Solo.

**Activité** (`activite/<date>.md`) : `analyse` (ce qui a été fait + pourquoi),
`sprint` (`{nom, statut, capacite, engages, completes, progression, joursRestants}`),
`kanban` (`{colonnes:[{titre, couleur, cartes:[{titre, description, points}]}]}`),
`gantt` (`{taches:[{nom, debut, fin, couleur}]}`, dates `AAAA-MM-JJ`).

**Diagrammes hiérarchiques** — bloc `sitemap`, en **vraies cards** (icône emoji +
titre + description). `direction: lr` (gauche→droite) pour l'architecture, défaut
`tb` (haut→bas) pour le routage :
```yaml
::: sitemap
---
direction: lr            # tb (défaut) | lr
racine:
  nom: App
  icone: "🧩"
  enfants:
    - { nom: UI, icone: "🖥️", description: "React" }
---
:::
```

**Arborescence** (`architecture/dossier.md`) — bloc `arborescence`, dossiers
**repliables** + fichiers (icône selon l'extension). Représente le réel pour
**comprendre l'existant** :
```yaml
::: arborescence
---
racine:
  nom: "src/"
  enfants:
    - { nom: "main.ts" }
    - nom: "lib/"
      enfants: [ { nom: "util.ts" } ]
---
:::
```

**Audit** (`audit/<date>.md`, horodaté comme l'activité) — un fichier par audit,
contenant **plusieurs** blocs `treemap`, un par dimension (sécurité, fiabilité,
fonctionnel…). Surface ∝ `valeur` ; couleur via `severite` (`critique`/`eleve`/
`moyen`/`faible`/`info`) ou `couleur`. **Chaque tuile dit clairement le problème** :
mets un `resume` (phrase courte affichée **sur la tuile**, lisible d'un coup d'œil).
Au clic, un panneau de détail s'ouvre → **détaille au maximum** : `icone`,
`description` (markdown, **blocs de code/traceback OK**), `items` (findings),
`recommandation` (markdown), `trace` (traceback/logs/données brutes → bloc de code).
Hiérarchie via `enfants`.
```yaml
::: treemap
---
titre: Sécurité
noeuds:
  - nom: "Dépendances vulnérables"
    valeur: 12
    icone: "🔑"
    severite: critique
    resume: "3 CVE critiques dans les libs directes"
    description: "**3 CVE** critiques dans les dépendances directes."
    items: ["lib-x < 2.1 (RCE)", "lib-y (XSS)"]
    recommandation: "Mettre à jour et re-scanner."
  - { nom: "Auth", valeur: 5, icone: "🔒", severite: moyen, description: "MFA absent." }
  - nom: "Config"
    icone: "⚙️"
    enfants:
      - { nom: "TLS", valeur: 2, severite: faible }
      - { nom: "CORS", valeur: 1, severite: faible }
---
:::
```

**Tests** (`test/<nom>.md`, un scénario par fichier) — décris le **workflow
complet** du test en couloirs (swimlane / BPMN) : `couloirs` = acteurs/systèmes,
`etapes` = suite ordonnée `{couloir, nom, type, …}`. `type` ∈ `debut` / `action` /
`decision` / `test` (assertion) / `erreur` / `fin`. Par étape : `statut` (`ok` /
`echec`, marquage clair), `detail` (court), et au clic `description` (markdown),
`attendu` / `obtenu`, `trace` (traceback/logs en bloc de code).
```yaml
::: swimlane
---
titre: "Inscription (E2E)"
couloirs: [Utilisateur, Frontend, API, BD]
etapes:
  - { couloir: Utilisateur, nom: "Saisit le formulaire", type: debut }
  - { couloir: Frontend, nom: "Validation champs", type: action }
  - { couloir: API, nom: "Email déjà pris ?", type: decision }
  - { couloir: BD, nom: "INSERT user", type: action }
  - { couloir: API, nom: "201 + token", type: test, detail: "assert status 201" }
  - { couloir: Utilisateur, nom: "Redirigé /accueil", type: fin }
---
:::
```

**État réel git** : la page Git lit le **dépôt local** (branche, status, commits,
branches, tags) directement — pas besoin de le décrire dans `.solo/git/`. Mets-y
plutôt les infos qui n'existent pas en local (compte/URL distante, conventions).

## Citer un élément — `[[code]]`

Partout où tu écris du texte (corps d'un bloc, description, note), **`[[code]]`**
cite un élément de connaissance, et Solo en fait un lien vers son écran :

- `[[hh-12]]` — un élément par son `code` (action, feature, thème…) ;
- `[[solo-ux-mobile]]` — une idéation par son nom (`ideation:` du front-matter) ;
- `[[reunion-client]]` — une note par son code (`.solo/notes/<code>.md`) ;
- `[[hh-12|le paiement]]` — le même lien, avec le texte à afficher.

Un code inconnu reste lisible (souligné en pointillé) : n'invente pas de code,
cite ceux qui existent. Dans une cellule de tableau, n'utilise pas la forme
`[[code|libellé]]` : la barre y sépare les colonnes.

## Notes — `.solo/notes/<code>.md`

Des notes écrites par la personne dans Solo (Documents › Notes), recopiées ici
pour que **tu** les lises : contexte, décisions, questions. Front-matter
`titre:`, puis du markdown avec blocs `:::` et mentions `[[code]]`. Tu peux y
répondre **dans le fichier** (ajoute à la suite, ne réécris pas ce qu'elle a
écrit) ou en créer une : Solo les relit à sa synchronisation des notes. Si la
personne a modifié la même note dans Solo entre-temps, Solo ne fusionne rien :
il lui demande quelle version garder.

**Chaque composant d'une note porte un identifiant**, en propriété `code` :
`stx1` le premier tableau, `sdx1` la première décision, `sgx1` un diagramme,
`scx1` une carte, `shx1` un titre (un autre type : `s` + son initiale + `x`).
La personne vise ses blocs par lui, au clavier ou à la voix (« ajoute 3, 4 dans
stx1 », « supprime sdx2 ») :

```md
::: tableau
---
code: stx1
entetes: ["Pays", "Capitale"]
lignes:
  - ["Burkina Faso", "Ouagadougou"]
---
:::
```

- **Garde chaque `code` tel quel** : ne le renumérote pas, ne le réattribue
  pas, même si tu réordonnes ou retires d'autres blocs.
- Un bloc que **tu** ajoutes reçoit le **premier numéro libre** de son préfixe
  (s'il y a `stx1` et `stx3`, le suivant est `stx2`).
- Une ligne de plus dans un tableau va à la fin de `lignes` ; ne réécris pas
  les lignes existantes.
- Dans ta réponse, **nomme le bloc par son code** (« j'ai complété stx1 ») :
  c'est ainsi que la personne le retrouve.

## Ce que Solo écrit aussi — relis avant de réécrire

`.solo/` n'est pas écrit que par toi. Depuis Solo (au bureau **et au
téléphone**, parfois hors connexion puis rejoué), la personne modifie :

| Fichier | Ce que Solo y écrit |
|---|---|
| `fiche.md` | une section à la fois (les blocs typés qu'elle montre), ou le fichier entier |
| `acces.md` | un nouveau bloc `::: acces`, **ajouté à la fin**, avec un `code` unique |
| `script/<nom>.md` | un nouveau fichier, ou des commandes **ajoutées à la fin** de `commandes` (un `code` unique, `ordre` à la suite) |
| `notes/<code>.md` | les notes et leurs composants identifiés |

Donc, avant d'écrire l'un de ces fichiers :

1. **Relis-le juste avant** de l'écrire — pas de mémoire, pas depuis le début
   de la session : il a pu changer entre-temps.
2. **Garde ce qui y a été ajouté** : un bloc, un accès, une commande qui porte
   un `code` que tu n'as pas écrit vient de la personne. Corrige-le si le code
   du projet le contredit, mais ne le supprime pas en silence ; signale-le.
3. **Ne change jamais un `code` existant** : Solo, les mentions `[[code]]` et la
   voix s'en servent pour retrouver l'élément.
4. Ajoute **à la suite** plutôt que de réordonner : un fichier réordonné semble
   entièrement réécrit dans les versions que Solo garde.

Solo, lui, n'écrase pas ton travail : il n'écrit la fiche que si elle n'a pas
changé depuis que la personne a commencé sa modification.

## 4. Mettre à jour efficacement

L'ingestion est **par fichier** : ré-écrire un fichier `.solo/` **remplace**
exactement cet élément (dédup par chemin). Tu n'as donc jamais à tout régénérer.

- **Touche seulement le(s) fichier(s) concerné(s)** par ton changement, pas tout
  `.solo/` : migration/schéma → `db/db.md` · nouvelle route/page → `architecture/routage.md`
  · stack modifiée → `stack/technologie.md` · dépendance/commande → `script/*.md`
  · travail du jour → `activite/<AAAA-MM-JJ>.md` (un fichier par jour).
- **Un type = un fichier** : mets l'info à sa place unique, ne duplique pas.
- **Méta projet** (`description`/`promesse`/`etat`/`categorie`) → front-matter de `fiche.md`.
- **Réutilise le bon bloc** (table §3) plutôt que du markdown libre : Solo en tire
  un rendu riche (graphe, dictionnaire, kanban, gantt, sitemap, arborescence…).
- **Ne redécris pas ce que Solo audite en direct** : l'état git local et la
  structure réelle de la BD sont lus automatiquement — documente seulement
  l'**intention** (dictionnaire attendu, conventions, compte distant).
- Après écriture, l'utilisateur **synchronise** la catégorie dans Solo
  (ré-ingestion ciblée de `.solo/<catégorie>/`), donc garde chaque fichier
  cohérent et autonome.

Décris les **accès** du projet dans `.solo/acces.md` : toutes les portes par
lesquelles on atteint l'application ou ses données depuis l'extérieur. Commande
**atomique** ; elle alimente l'onglet **Projet › Lancement** (une tuile par
accès, le détail au clic droit) et range l'onglet **Projet › Identifiants** par
accès.

Un accès, c'est par exemple : le site (local, recette, production), l'app
mobile (lien d'installation), l'app de bureau, l'API, la base de données en
local **et** en ligne, l'interface d'administration, un serveur SSH, un
stockage de fichiers. Cherche-les dans la configuration réelle : `.env*`,
fichiers de config, `docker-compose`, `.solo/db/`, `.solo/script/`, le README,
la CI, les seeders (comptes d'administration), et **le dossier de production**
quand il existe (`serv/`, `server/` à la racine : le `.env` et les scripts SQL
de la version en ligne). N'invente aucune adresse : un accès dont tu ignores
l'adresse s'écrit sans `adresse`, et sa description dit ce qui manque.

**Un accès doit être exploitable tel quel.** Donne tout ce qu'il faut pour y
entrer, **identifiants de connexion compris** : l'identifiant lisible (email du
compte admin, utilisateur de la base, hôte, port, base) dans `champs`, et le mot
de passe, le jeton ou la clé par sa **clé** dans `secrets`. Un panel
d'administration sans le compte qui y entre n'est pas un accès utilisable.

**Un accès n'est pas un script.** Un script démarre l'application sur la
machine (`.solo/script/`) ; un accès y **mène**. Une app livrée en build (APK,
installateur Windows, paquet…) est un accès qui déclare son exécutable et sa
version : `build` est soit le **chemin du fichier produit** dans le projet
(construit sur la machine : le bouton le lance là et le télécharge au téléphone
par le tunnel), soit **l'adresse** d'où on l'obtient — release git, page de
store, lien direct. `source` dit d'où il vient (`plateforme` · `git` · `store`
· `lien`) ; sans elle, Solo la déduit. **Préfère une release git** quand le
dépôt en a une : elle reste joignable machine éteinte. `build` en porte alors
l'adresse (l'asset, pas la page), et `fichier` le chemin du même build dans le
projet : la machine lance son fichier, le téléphone suit la release. Un dépôt
privé demande d'être connecté au service git pour télécharger : dis-le dans
`champs`. Relis la version dans le manifeste
(`pubspec.yaml`, `tauri.conf.json`, `package.json`, `build.gradle`) **au moment
d'écrire**, et mets-la à jour quand tu reconstruis.

```md
---
titre: Accès
---

::: acces
---
code: site-prod                # stable, unique dans le fichier
nom: Site — production
genre: web                     # web · android · ios · bureau · api · bd · admin · ssh · stockage · autre
environnement: production      # local · recette · production… (« local » = sur cette machine)
adresse: https://exemple.fr
---
Ce qu'il faut savoir pour y entrer, en une ou deux phrases.
:::

::: acces
---
code: bd-prod
nom: Base de données — production
genre: bd
environnement: production
adresse: db.exemple.fr:3306
champs:                        # ce qu'il faut pour se connecter, HORS secrets
  hote: db.exemple.fr
  port: 3306
  base: exemple
  utilisateur: exemple_app
secrets: [DB_PASSWORD]         # les CLÉS du coffre dont l'accès a besoin
---
:::

::: acces
---
code: admin-prod
nom: Administration — production
genre: admin
environnement: production
adresse: https://exemple.fr/admin
champs:
  email: admin@exemple.fr      # le compte qui entre, en clair : ce n'est pas un secret
secrets: [ADMIN_PASSWORD]
---
:::

::: acces
---
code: app-android
nom: App Android
genre: android
environnement: production
build: https://github.com/orga/depot/releases/download/mobile-v1.4.2/depot-mobile-1.4.2.apk
fichier: apps/mobile/build/app/outputs/flutter-apk/app-release.apk   # le même, construit ici
version: "1.4.2"
source: git                    # plateforme · git · store · lien
champs:
  dépôt: "privé — connecté à GitHub pour télécharger"
---
:::
```

**Les secrets ne s'écrivent jamais ici.** `secrets:` ne cite que des **clés**
(`DB_PASSWORD`) ; leur valeur vit chiffrée dans le coffre de Solo. Pour une clé
qui n'y est pas encore, ajoute-la à `.solo/secrets.md` (voir `/solo-secrets`) :
Solo la range au coffre à la synchronisation et efface la valeur du fichier.
Un mot de passe, un jeton ou une clé privée écrits dans `champs` resteraient en
clair dans la connaissance et dans git.

**La personne ajoute aussi des accès depuis Solo** (« Nouvel accès », au bureau
ou au téléphone) : ils arrivent **à la fin** du fichier. Relis `.solo/acces.md`
juste avant de l'écrire, garde ces blocs et leur `code` (complète-les si la
configuration en dit plus, ne les supprime pas en silence), et ajoute les
tiens à la suite.

Termine par la liste des accès, ceux dont l'adresse manque, les clés citées qui
ne sont pas encore dans `.solo/secrets.md`, et la catégorie à « Synchroniser » :
`acces` (plus `secrets` si tu as complété `.solo/secrets.md`).

$ARGUMENTS

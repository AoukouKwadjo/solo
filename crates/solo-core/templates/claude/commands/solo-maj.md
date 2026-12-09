Mets à jour la connaissance `.solo/` de ce projet en suivant le contrat
`.claude/design/solo-contract.md` (surtout §4 « Mettre à jour efficacement »).
Commande **composée** : elle n'appelle que les commandes atomiques **concernées par
ce qui a changé**, jamais toutes.

1. Identifie ce qui a changé (git diff, contexte de la session).
2. Pour CHAQUE changement, applique la commande du **seul** fichier concerné :

| Ce qui a changé | Fichier `.solo/` | Commande |
|---|---|---|
| analyse fonctionnelle, méta projet | `fiche.md` | `/solo-fiche` |
| lancer l'app, build, test, créer un projet du même type | `script/*.md` | `/solo-lancement` |
| schéma / migration BD | `db/db.md` (+ `diagramme/mcd/` s'il existe) | `/solo-mcd` |
| dépendance / stack | `stack/technologie.md` (front-matter `couches`) | — |
| composants / architecture | `stack/architecture.md` (`sitemap` `direction: lr`) | — |
| route / page / navigation | `architecture/routage.md` (`sitemap`) | — |
| structure de dossiers | `architecture/dossier.md` (`arborescence`) | — |
| un workflow a changé | `diagramme/sequence/`, `diagramme/cas-utilisation/` s'ils existent | `/solo-sequence`, `/solo-cas-utilisation` |
| un accès (site, API, base, admin…) | `acces.md` | `/solo-acces` |
| identifiants | `secrets.md` (chiffrés au vault à l'ingestion) | `/solo-secrets` |
| travail du jour | `activite/<AAAA-MM-JJ>.md` | `/solo-activite` |

3. Utilise le **bon bloc** `:::` (pas de markdown libre) — Solo en tire le rendu.
4. Ne touche QUE les fichiers concernés (l'ingestion est par fichier = upsert).
5. Ne redécris PAS l'état git local ni la structure réelle de la BD (audités en direct).
6. Ne touche **jamais** aux personas (`.solo/personas/`, `reports/`) : ils
   décrivent le terrain, pas le code, et ne changent pas avec lui.
7. Aucun secret en clair (→ vault).
8. **Relis chaque fichier juste avant de l'écrire** : Solo y écrit aussi
   (`fiche.md`, `acces.md`, `script/*.md`, `notes/`, depuis l'app ou le
   téléphone). Garde ce que la personne a ajouté, ne change aucun `code`
   existant (contrat, « Ce que Solo écrit aussi »).
9. Lis `.solo/notes/` : une note peut demander ce changement, ou y répondre.

Termine par la liste des fichiers écrits et la catégorie à « Synchroniser ».

Cible (si précisée) : $ARGUMENTS

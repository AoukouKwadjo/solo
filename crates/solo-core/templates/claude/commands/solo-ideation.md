Orchestre la **chaîne d'idéation complète** pour une idée : de l'exploration des
features jusqu'aux tâches priorisées et aux diagrammes de conception, dans
`.solo/idee/` puis `.solo/diagramme/`. Commande **composée**, étape par étape, avec
**validation humaine entre chaque étape** (ne pas tout enchaîner en silence).

L'argument `$ARGUMENTS` est le **nom de l'idéation** (slug court et stable, ex.
`fasogame-mvp`). **Plusieurs idéations indépendantes** coexistent dans un projet ;
chacune est nommée et datée pour l'historisation / le rollback.

Règles d'idéation (à propager à CHAQUE sous-étape) :
- **Front-matter obligatoire** sur tout fichier `.solo/idee/…` : `ideation: <nom>`
  (l'argument) + `date: <AAAA-MM-JJ du jour>`. C'est ce qui regroupe/filtre les
  éléments dans Solo (les fichiers restent à plat, jamais de sous-dossier daté).
- **Codes/`cle` préfixés par l'idéation** (ex. `fasogame-…`) → uniques dans le
  projet (la dédup et la résolution de relations sont globales au projet).
- **Contextualise** l'analyse avec le titre + la description du projet (déjà dans
  `CLAUDE.md`), les **personas** s'il y en a (`.solo/personas/`, `reports/` — lus,
  jamais modifiés) et, si fourni, le **système de référence** à analyser.

Pour faire **valider chaque étape par les personas** du projet plutôt que par
l'humain seul, utilise `/solo-ideation-personas` (même chaîne, avis visibles dans
Persona › Analyses).

La chaîne — chaque étape est une commande que tu peux aussi lancer seule :

1. **Mind map** (`/solo-mindmap`) — explore les features (feature/existant/outil)
   dans `mindmap/<sujet>.md` (**plusieurs mindmaps** possibles : general/technique/
   fonctionnel/design). Trie : retenir / abandonner / **problématique**.
2. **How-How** (`/solo-howhow`, composée) — pour chaque feature problématique,
   **Ishikawa puis TRIZ sont déroulés automatiquement**, puis la cascade
   « comment ? » jusqu'aux actions `retenu: true` avec `impact`/`effort` et
   relations `depend_de`. Solo n'affiche que le How-How.
3. **Domaines** (`/solo-domaines`) — découpe en **thèmes/sous-thèmes métier (DDD,
   MECE)** dans `domaines/<ideation>.md` (WBS).
4. **Priorisation** — matrice **Impact × Effort des tâches** (quick wins d'abord) ;
   rien à écrire : l'onglet lit `impact`/`effort` des actions et **filtre par
   thème**. Vérifie avec l'utilisateur que l'ordre lui convient.
5. **Workflow** (`/solo-workflow`) — un **swimlane d'exécution par thème**
   (`workflow/<theme>.md`).
6. **Technologie** (`/solo-techno`) — archi logicielle finale + choix
   technologiques + dépendances dans `techno/<ideation>.md`. Pont vers la création.
7. **Diagrammes** (`/solo-diagrammes`, composée) — cas d'utilisation et séquences
   des workflows, MCT des actions retenues, MCD. Sans cette étape, l'onglet
   Diagrammes les **dérive** déjà ; elle ajoute ce que la dérivation ne sait pas.

Principes non négociables :
- **Tu génères et décides tout** (tri, causes, principes retenus, priorités,
  dépendances). **Solo ne déduit rien de sémantique** : il ingère, relie, affiche,
  et ne dérive que des projections déterministes (Domaines, matrice, diagrammes).
- Respecte le format `.claude/design/knowledge-syntax.md` et les `code` stables
  (les relations les référencent).
- **Confirme entre chaque étape** avant de passer à la suivante (validation
  humaine) — sauf à l'intérieur d'une commande composée qui dit le contraire
  (Ishikawa → TRIZ → How-How s'enchaînent seuls). N'invente pas : base-toi sur
  l'idée réelle.

Ne touche qu'à `.solo/idee/` et `.solo/diagramme/`. Les onglets des modules
**Idéation** et **Diagrammes** s'alimentent au fur et à mesure (après
« Synchroniser »).

Nom de l'idéation (+ idée / système de référence à explorer) : $ARGUMENTS

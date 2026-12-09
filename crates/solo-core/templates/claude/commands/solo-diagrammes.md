Produit **les quatre diagrammes de conception** du projet. Commande **composée** :
elle enchaîne les commandes atomiques, dans cet ordre, **sans s'arrêter entre
elles** (chacune ne fait qu'écrire un fichier, rien n'est irréversible).

1. **`/solo-mcd`** — le MCD, depuis le code (migrations, modèles) et `db/db.md`.
   En premier : les autres diagrammes nomment les données qu'il pose.
2. **`/solo-cas-utilisation <workflow>`** — pour **chaque** workflow de
   `.solo/idee/workflow/`.
3. **`/solo-sequence <workflow>`** — pour chaque workflow, ses étapes importantes.
4. **`/solo-mct <principe>`** — pour chaque How-How qui porte des actions
   `retenu: true`.

Suis pour chaque étape les règles de sa commande (format, front-matter
`workflow:`/`source:` qui remplace le diagramme dérivé, ne touche qu'à son
dossier `.solo/diagramme/<type>/`).

**Ce qui existe déjà** : sans ces fichiers, l'onglet **Diagrammes** dérive déjà
chaque diagramme de ce que le projet sait. Ne produis donc un fichier que là où
tu apportes une décision que la dérivation ne peut pas prendre (vrais acteurs,
messages réels, règles d'émission, cardinalités). Un workflow trivial peut garder
son diagramme dérivé : dis-le plutôt que d'écrire une copie.

S'il n'y a ni workflow ni How-How (pas d'idéation), ne fais que le MCD et
signale que les trois autres attendent `/solo-ideation`.

Termine par un tableau : diagramme · source · fichier écrit (ou « dérivé gardé »
et pourquoi). L'utilisateur clique ensuite « Synchroniser » dans l'onglet.

Restriction éventuelle (un type, un workflow) : $ARGUMENTS

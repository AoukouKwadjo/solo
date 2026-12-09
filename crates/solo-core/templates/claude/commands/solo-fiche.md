Écris ou mets à jour la **fiche du projet**, `.solo/fiche.md` : sa vitrine,
l'analyse fonctionnelle du produit, sans tâches. Commande **atomique** ; elle
alimente l'onglet **Projet › Fiche** et les attributs du projet dans Solo.

Sources, dans l'ordre : le code réel (README, routes, modèles, écrans, tests),
`CLAUDE.md`, la fiche existante. **Ne recopie pas la fiche existante** : relis-la
contre le code et corrige ce qui a changé. Chaque synchronisation qui change le
fichier devient une **version** que Solo garde : ne crains pas de réécrire.

La personne modifie aussi la fiche **depuis Solo**, section par section, au
bureau comme au téléphone. **Relis `.solo/fiche.md` juste avant de l'écrire**
(pas de mémoire) : ce qu'elle y a changé est une décision de sa part. Garde
ses formulations quand le code ne les contredit pas, garde chaque partie dans
**son** bloc typé (c'est par type de bloc que Solo découpe les sections à
modifier), et ne change aucun `code` existant.

## La fiche est décomposée, pas rédigée

Solo met chaque partie en scène séparément, en sections repliables (cartes,
listes, frise). Écris donc **une idée par bloc typé**, jamais une prose qui
mélange tout dans `analyse`.

Front-matter (lu par Solo, comparé aux attributs du projet dans Paramètres) :

```yaml
---
description: "<une phrase : ce que fait le produit, pour qui>"
promesse: "<l'accroche, huit à douze mots, sans jargon>"
etat: <actif | pause | termine | idee>
categorie: [<web | mobile | desktop | api | outil | …>]
---
```

Puis les blocs, dans cet ordre (un bloc absent est une section qui ne s'affiche
pas — n'invente rien pour le remplir) :

```md
::: titre
<Nom du produit>
:::

::: probleme
<Le problème résolu, en deux ou trois phrases.>

- <une douleur concrète, chiffrée si le code ou les docs le permettent>
- <une autre>
:::

::: public
---
cibles:
  - { nom: "<qui>", besoin: "<ce qu'il ou elle en attend>", persona: P3 }
---
:::

::: perimetre
---
dans: ["<ce que le produit fait>", "…"]
hors: ["<ce qu'il ne fait pas, volontairement>", "…"]
---
:::

::: tableau
---
entetes: [Module, Rôle, État]
lignes:
  - ["<module>", "<son rôle en une phrase>", "fait"]
---
:::

::: diagramme
flowchart LR
  …
:::

::: decision
---
titre: "<la décision, en une ligne>"
date: "<AAAA-MM-JJ si connue>"
---
<Pourquoi, et ce qu'elle a écarté.>
:::
```

Règles :
- **État d'un module** : `fait`, `partiel`, `prévu` ou `abandonné` — Solo en
  tire la couleur et la barre d'avancement.
- **Public** : `persona` seulement si un code `P<n>` existe dans
  `.solo/personas/` ou `reports/`. Ne résume ni ne modifie les personas.
- **Décisions** : un bloc `decision` par décision structurante, titré.
- **Ce qu'une autre page montre déjà n'entre pas** : ni les scripts de
  lancement (`.solo/script/`), ni les technologies (`.solo/stack/`), ni les
  idéations, ni les personas. La fiche les mentionne d'elle-même.
- Pas de tâches (elles vivent dans l'idéation et l'activité), aucun secret.

Ne touche qu'à `.solo/fiche.md`. Termine en rappelant de cliquer
« Synchroniser » dans **Projet › Fiche**.

Précision éventuelle : $ARGUMENTS

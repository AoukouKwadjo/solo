Va d'un **problème** jusqu'aux **actions exécutables**, et écris/mets à jour
`.solo/idee/how-how/<principe>.md`. Commande **composée** : elle déroule d'abord
**Ishikawa puis TRIZ, automatiquement et sans demander de validation**, puis la
cascade How-How. Seul le How-How est affiché dans Solo : Ishikawa et TRIZ sont des
étapes de raisonnement, gardées en fichiers parce que le How-How les cite.

## Enchaînement

1. **`/solo-ishikawa <probleme>`** — les causes du problème (feature
   problématique du mind map), dans `.solo/idee/ishikawa/<probleme>.md`.
   Si ce fichier existe et couvre déjà le problème, réutilise-le tel quel.
2. **`/solo-triz <cause>`** — pour **chaque** cause à fort impact qui cache une
   contradiction : contradiction + principes inventifs, dans
   `.solo/idee/triz/<cause>.md`.
3. **La cascade How-How** ci-dessous, pour **chaque** principe retenu : un fichier
   `how-how/<principe>.md`. Les relations TRIZ `resout` doivent viser les `code`
   d'actions que tu écris ici.

Ne t'arrête pas entre 1, 2 et 3 : la validation humaine a lieu **après** le
How-How, sur les actions (c'est elles qui deviennent des tâches). À la fin,
résume la chaîne : problème → causes retenues → principes → actions.

## La cascade How-How (étape 3)

Objectif : partir d'un principe et répondre « comment concrètement ? » sur
plusieurs niveaux, jusqu'à des **actions exécutables** (une commande, un fichier,
une PR). Ces actions retenues deviendront des tâches.

Front-matter OBLIGATOIRE (identifie l'idéation), sur les trois sortes de fichiers :
```yaml
---
ideation: <slug-idéation>
date: AAAA-MM-JJ
---
```
Nom de fichier et `code` internes **préfixés par l'idéation** (unicité globale).

Structure :
- `::: titre` puis `::: analyse` — rappelle en une phrase le problème et la cause
  d'origine (l'onglet n'affiche plus Ishikawa ni TRIZ : c'est ici qu'on les lit).
- **Un bloc `::: swimlane`** (EXACTEMENT comme l'onglet Test) : couloirs
  `[Principe, Comment, Action, Résultat]`, la cascade en étapes. Chaque étape :
  `- { couloir: …, nom: "…", type: action, detail: "…", description: "…" }`.
  - `nom` = libellé court (pas `titre`) ; `type` ∈ `debut`/`action`/`decision`/`fin` ;
    **pas de champ `ordre`** (l'ordre = celui de la liste).
  - **`detail`** = une phrase courte affichée sous le nœud.
  - **`description`** = le **détail riche affiché AU CLIC** : objectif, règles
    métier, cas limites, critères d'acceptation, en **markdown** (guillemets ;
    `\n\n` pour les paragraphes, `- ` pour des puces).
- **Un bloc `::: action`** par feuille actionnable — sert la **priorisation, le
  graphe et le MCT dérivé** : props `{ code: <slug>, retenu: true, titre, impact:
  0..5, effort: 0..5, priorite }`. Le `titre` doit **matcher le `nom`** de l'étape
  correspondante du swimlane. Corps = résumé bref.
- **Un bloc `::: relations`** : dépendances entre actions `{ de: <code>, type:
  depend_de, vers: <code> }` (l'action `de` dépend de l'action `vers`). Ces
  dépendances dessinent aussi le **MCT dérivé** (Diagrammes › MCT).

**Règle** (à toi de trancher) : descends jusqu'à une action **exécutable en une
tâche** ; marque `retenu: true` sur les feuilles réalisables et arrête-toi là.
Décide **toi** impact / effort / priorité (Solo ne calcule aucun score).

Ne touche qu'à `.solo/idee/ishikawa/`, `.solo/idee/triz/` et `.solo/idee/how-how/`.
Alimente les onglets **How-How**, **Domaines**, **Priorités**, et le **MCT**.

Problème (feature problématique du mind map) ou principe déjà connu : $ARGUMENTS

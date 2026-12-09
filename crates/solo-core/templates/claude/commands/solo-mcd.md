Dessine le **modèle conceptuel de données** (MCD, Merise) du projet et écris
`.solo/diagramme/mcd/<nom>.md` (`principal` par défaut). Commande **atomique** ;
elle alimente l'onglet **Diagrammes › MCD**.

## Ce qui existe déjà

Sans ce fichier, Solo **dérive** un MCD du dictionnaire de `.solo/db/db.md` :
une table = une entité, une colonne `<table>_id` = une association aux
cardinalités **supposées** (1,1 côté porteur, 0,n côté référencé), une table de
liaison pure = une association n-n. Ce que tu décides et que la dérivation ne
peut pas savoir :

- les **noms d'associations** (des verbes : « contient », « réserve »), pas des
  noms de colonnes ;
- les **cardinalités réelles** (une clé étrangère facultative est un 0,1) ;
- les **associations porteuses de données** (une date, une quantité) ;
- ce qui est une entité **conceptuelle** et ce qui n'est qu'un détail technique
  (tables de jobs, de cache, de migrations : hors MCD).

Pars du code réel — migrations, modèles, relations ORM — et de `.solo/db/db.md`.
Si le schéma a changé, mets aussi à jour le dictionnaire de `db/db.md`.

## Format

Front-matter : `source: db` (il **remplace** le MCD dérivé de `db/db.md`),
`date: AAAA-MM-JJ`.

```md
::: titre
MCD — <projet ou sous-domaine>
:::

::: analyse
Le périmètre, les choix de modélisation, ce qui est volontairement hors MCD.
:::

::: mcd
---
entites:
  - nom: Projet
    attributs:
      - { nom: id, type: entier, cle: true }
      - { nom: nom, type: texte }
  - nom: Tache
    attributs: [id, titre, statut]
associations:
  - nom: contient
    entites:
      - { entite: Projet, cardinalite: "0,n" }
      - { entite: Tache, cardinalite: "1,1" }
  - nom: etiqueter
    entites:
      - { entite: Tache, cardinalite: "0,n" }
      - { entite: Etiquette, cardinalite: "0,n" }
    attributs: [{ nom: depuis, type: date }]
---
:::
```

Cardinalités **Merise**, écrites du côté de l'entité (combien de fois une
occurrence participe) ; Solo les convertit lui-même en pattes de corbeau. Ne
touche qu'à `.solo/diagramme/mcd/` (et `.solo/db/db.md` si le dictionnaire est
périmé).

Nom du MCD (défaut `principal`) : $ARGUMENTS

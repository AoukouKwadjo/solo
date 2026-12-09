Dessine le **diagramme de séquence** des étapes importantes d'un workflow et écris
`.solo/diagramme/sequence/<workflow>.md` (un fichier par workflow). Commande
**atomique** ; elle alimente l'onglet **Diagrammes › Séquence**.

## Ce qui existe déjà

Sans ce fichier, Solo **dérive** une séquence du swimlane
`.solo/idee/workflow/<workflow>.md` : un participant par couloir, une flèche à
chaque changement de couloir, les actions d'un même couloir résumées. Ce que tu
apportes :

- seulement les **étapes importantes** — un échange entre participants, une
  décision, un appel à un système externe, un retour qui change la suite ;
- de vrais **messages** (ce qui est demandé, ce qui est rendu), avec les
  **retours** ;
- des **notes** pour les règles qui comptent (délai, condition, idempotence).

Lis le workflow, le code concerné s'il existe (routes, services, appels
externes) et `.solo/stack/architecture.md`.

## Format

Front-matter : `workflow: <clé du fichier workflow>` (il **remplace** le dérivé
de ce workflow dans Solo), `ideation:` s'il y a lieu, `date: AAAA-MM-JJ`.

```md
::: titre
Séquence — <thème>
:::

::: analyse
Le scénario dessiné (nominal, ou l'exception qui compte), et ce qui est omis.
:::

::: sequence
---
participants:
  - { code: client, nom: "Client", type: humain }
  - { code: api, nom: "API", type: systeme }
  - { code: ligdi, nom: "LigdiCash", type: systeme }
messages:
  - { de: client, vers: api, texte: "Choisit un plan" }
  - { de: api, vers: ligdi, texte: "Crée la transaction" }
  - { de: ligdi, vers: api, texte: "URL de paiement", retour: true }
  - { note: "le statut est revérifié côté serveur, jamais lu du navigateur", sur: [api, ligdi] }
---
:::
```

Ordre = ordre de la liste. Ne touche qu'à `.solo/diagramme/sequence/`.

Workflow (clé du fichier `.solo/idee/workflow/<clé>.md`) : $ARGUMENTS

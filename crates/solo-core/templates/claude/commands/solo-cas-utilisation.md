Dessine le **diagramme de cas d'utilisation** d'un workflow et écris
`.solo/diagramme/cas-utilisation/<workflow>.md` (un fichier par workflow). Commande
**atomique** ; elle alimente l'onglet **Diagrammes › Cas d'utilisation**.

## Ce qui existe déjà

Sans ce fichier, Solo **dérive** déjà un diagramme du swimlane
`.solo/idee/workflow/<workflow>.md` (un couloir = un acteur, une étape d'action =
un cas). Ton travail est de faire mieux que cette dérivation, pas de la recopier :

- de vrais **acteurs** — les gens et les systèmes externes, pas les couloirs
  techniques (« CI », « Vérification » ne sont pas des acteurs) ;
- des cas formulés comme **un but de l'acteur** (« Payer son abonnement »), pas
  comme une tâche de développement ;
- les **inclusions** (toujours exécutées) et **extensions** (conditionnelles).

Lis le workflow, `.solo/fiche.md` et les personas (`.solo/personas/`, `reports/`)
s'il y en a : les acteurs humains devraient y correspondre.

## Format

Front-matter : `workflow: <clé du fichier workflow>` (c'est lui qui **remplace**
le dérivé de ce workflow dans Solo), `ideation:` si le workflow en porte une,
`date: AAAA-MM-JJ`.

```md
::: titre
Cas d'utilisation — <thème>
:::

::: analyse
Le périmètre, les acteurs retenus et pourquoi, ce qui est laissé hors système.
:::

::: cas-utilisation
---
systeme: "<nom du système>"
acteurs:
  - { code: client, nom: "Client" }                       # humain par défaut
  - { code: ligdicash, nom: "LigdiCash", type: systeme }  # système externe
cas:
  - { code: payer, nom: "Payer l'abonnement", acteurs: [client, ligdicash], inclut: [verifier] }
  - { code: verifier, nom: "Vérifier le statut", acteurs: [ligdicash] }
  - { code: relancer, nom: "Relancer un paiement", acteurs: [client], etend: [payer] }
---
:::
```

`code` stables, en minuscules. Un cas sans acteur est permis (cas inclus). Ne
touche qu'à `.solo/diagramme/cas-utilisation/`.

Workflow (clé du fichier `.solo/idee/workflow/<clé>.md`) : $ARGUMENTS

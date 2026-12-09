Dessine le **modèle conceptuel de traitement** (MCT, Merise) des actions retenues
d'un principe How-How et écris `.solo/diagramme/mct/<principe>.md`. Commande
**atomique** ; elle alimente l'onglet **Diagrammes › MCT**.

## Ce qui existe déjà

Sans ce fichier, Solo **dérive** un MCT des actions `retenu: true` de
`.solo/idee/how-how/<principe>.md` et de leurs relations `depend_de` : chaque
action devient une opération, déclenchée par la fin de ses prérequis. Ce que la
dérivation ne peut pas savoir, et que tu décides :

- les **événements réels** qui déclenchent le traitement (une demande, une
  échéance, un retour d'un système externe), pas seulement « l'action X est faite » ;
- la **synchronisation** : `ET` (tous les événements) ou `OU` (l'un d'eux) ;
- les **règles d'émission** : une opération peut émettre des événements
  différents selon une condition (« si accepté » / « sinon »).

## Format

Front-matter : `source: <clé du How-How>` (il **remplace** le dérivé de ce
principe dans Solo), `ideation:` si le How-How en porte une, `date: AAAA-MM-JJ`.

```md
::: titre
MCT — <principe>
:::

::: analyse
Ce que le traitement fait, ses événements externes, ce qui reste hors périmètre.
:::

::: mct
---
evenements:
  - { code: ev-commande, nom: "Commande reçue", externe: true }
  - { code: ev-stock, nom: "Stock confirmé" }
  - { code: ev-rupture, nom: "Rupture signalée" }
operations:
  - code: op-verifier
    nom: "Vérifier le stock"
    declencheurs: [ev-commande]
    resultats:
      - { evenement: ev-stock, condition: "si disponible" }
      - { evenement: ev-rupture, condition: "sinon" }
  - code: op-livrer
    nom: "Livrer"
    declencheurs: [ev-stock, ev-paiement]
    synchro: ET
    resultats: [ev-livre]
---
:::
```

Un événement émis par une opération peut en déclencher une autre : c'est ce qui
enchaîne le MCT. Un code cité mais non déclaré est dessiné sous son code —
déclare-les tous. Ne touche qu'à `.solo/diagramme/mct/`.

Principe How-How (clé du fichier `.solo/idee/how-how/<clé>.md`) : $ARGUMENTS

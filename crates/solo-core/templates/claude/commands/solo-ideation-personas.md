Déroule une **idéation complète en la faisant valider, étape par étape, par les
personas du projet**. Commande **composée** : elle enchaîne les mêmes étapes que
`/solo-ideation`, mais la porte entre deux étapes n'est plus seulement ton
jugement : c'est un **panel de personas**, qui juge chaque élément depuis son
quotidien réel. Ce que le panel rejette ou réserve **change l'idéation avant
l'étape suivante**.

Résultat visible dans Solo, après « Synchroniser » :
- **Persona › Analyses** : chaque avis, filtrable par persona (`P<n>`) et par
  étape ;
- **Idéation** : les fichiers de chaque étape, déjà corrigés par le panel, avec
  sous le détail de chaque feature, action, thème ou étape **ce que les personas
  en ont dit**, et un bilan ✓ ~ ✗ dans l'en-tête ;
- **Diagrammes** : les cas d'utilisation, séquences et MCT se dérivent des
  workflows et des actions validés.

`$ARGUMENTS` = le **nom de l'idéation** (slug court et stable), suivi de l'idée
ou du système de référence à explorer.

## 0. Le panel — avant toute chose

Lis les personas là où Solo les lit : `.solo/personas/*.md`, `reports/*persona*`,
`docs/**/*persona*`. Chaque fiche porte un code stable `P<n>`.

- **Aucun persona** → arrête-toi. Propose `/solo-personas` : un panel inventé
  confirmerait tes propres idées, il ne validerait rien.
- **Ne modifie jamais** une fiche, ne crée pas de persona, ne complète pas un
  champ manquant. Le panel, c'est le corpus tel qu'il est.
- **Poids** de chaque persona : le tableau « Qui fait quoi : le poids réel » du
  corpus s'il le donne ; sinon, poids égaux. Un persona de **preuve C** compte
  pour moitié et chacun de ses avis porte l'étiquette `[INFÉRENCE]`.

## 1. Comment le panel juge un élément

Pour chaque élément produit par l'étape (feature, action, thème, étape de
workflow, choix technique) :

1. **Qui est concerné ?** Seuls les personas dont le quotidien est touché par
   l'élément donnent un avis. Les autres s'abstiennent, et ce n'est pas un vote
   favorable. Un élément qui ne concerne **aucun** persona est un signal en soi :
   dis-le.
2. **Chaque avis s'appuie sur un champ de la fiche**, cité entre parenthèses :
   Douleurs, Contraintes, Comment il ou elle fait aujourd'hui, Qui décide, À qui
   il ou elle fait confiance, Moments clés… Un avis qu'aucun champ ne soutient
   n'est pas un avis : ne le prête pas au persona.
3. **Verdict de l'élément**, pondéré par le poids des personas concernés :
   - `adopte` : le poids favorable l'emporte et aucune contrainte dure n'est
     heurtée ;
   - `reserve` : utile, mais une **contrainte dure** d'un persona concerné
     (connectivité, lecture, langue, coût, équipement, saison, confiance) n'est
     pas tenue. L'élément est **adapté** pour la tenir ;
   - `rejette` : le poids défavorable l'emporte, ou l'élément ne sert personne.

## 2. Appliquer le verdict avant de passer à l'étape suivante

Le panel ne commente pas : il corrige. Dans le fichier de l'étape, au même
endroit, avec les mêmes `code` :

| Étape | `rejette` | `reserve` |
|---|---|---|
| Mind map | `tri: abandonne`, avec la raison dans la description | `tri: probleme` : le How-How cherchera comment tenir la contrainte |
| How-How | l'action passe à `retenu: false` | l'action est reformulée pour tenir la contrainte ; `impact` révisé selon le poids des personas servis |
| Domaines | le thème est retiré ; ses tâches sont rattachées ailleurs ou abandonnées | le thème est redécoupé |
| Workflow | l'étape est retirée ou confiée à un autre acteur | l'étape est adaptée (canal, langue, hors ligne…) |
| Technologie | le choix est remplacé | le choix est complété (mode dégradé, coût, appareil) |

Ce qui a changé, tu l'écris aussi dans le champ `recommandation` de l'avis (§3).
Les règles de `/solo-ideation` restent valables partout : front-matter
`ideation:` + `date:`, `code` préfixés par l'idéation, format
`.claude/design/knowledge-syntax.md`.

## 3. Écrire les avis — `.solo/audit/ideation-<nom>-personas.md`

**Un seul fichier par idéation**, mis à jour à chaque étape (il ne s'horodate
pas : on le complète). Front-matter :

```yaml
---
ideation: <nom>
date: <AAAA-MM-JJ>
---
```

Puis `::: titre` (« Idéation <nom> jugée par les personas »), `::: analyse` (le
panel : qui, quel poids, quels niveaux de preuve), puis **un `::: treemap` par
étape**, ajouté quand l'étape est jugée :

```yaml
::: treemap
---
titre: "Idéation · Mind map"
etape: mindmap          # mindmap | how-how | sitemap | taches | techno
noeuds:
  - nom: "Paiement Mobile Money"
    cible: fasogame-paiement-momo   # le code exact de l'élément jugé
    verdict: reserve                # adopte | reserve | rejette
    severite: moyen                 # adopte → faible · reserve → moyen · rejette → eleve
    valeur: 8                       # poids des personas concernés (surface de la tuile)
    icone: "💳"
    resume: "Utile à P2 et P5, mais la data coûte cher en zone rurale"
    description: |
      Le débat du panel, en citant les personas par leur code (P2, P5…).
    items:
      - "**P2 — Awa** · adopte — paie déjà tout par Orange Money (Comment elle fait aujourd'hui)"
      - "**P5 — Issa** · reserve — 3G intermittente au village (Contraintes)"
    recommandation: |
      Feature passée en `tri: probleme` dans `mindmap/general.md` : le How-How
      doit prévoir une confirmation par SMS.
---
:::
```

`cible` est la clé du lien avec l'onglet Idéation. C'est le `code` exact de
l'élément : feature, action, thème. Pour une étape de workflow, c'est son `nom`
exact. Sans `cible` juste, l'avis reste visible dans Persona › Analyses, mais
pas sous l'élément.

**Idéation décrite par des scénarios** (ex. « arriver sur la plateforme », puis
« le quotidien ») : on garde **un seul fichier**. Le front-matter déclare les
scénarios, dans l'ordre où on les vit, et chaque nœud désigne le sien par son
`code` (`scenario:` sur le treemap vaut pour tous ses nœuds) :

```yaml
---
ideation: <nom>
date: <AAAA-MM-JJ>
scenarios:
  - { code: arrivee, titre: "Arriver et premiers pas" }
  - { code: quotidien, titre: "Le quotidien" }
---
```

Persona › Analyses montre alors, à côté du sélecteur d'idéation, un sélecteur
de scénario.

## 4. L'enchaînement

À chaque étape : produire → juger (§1) → corriger (§2) → écrire le treemap
(§3) → afficher le tableau de l'étape (élément · verdict · personas · ce qui a
changé) → étape suivante.

1. **Mind map** (`/solo-mindmap`). Le panel juge chaque feature.
2. **How-How** (`/solo-howhow` : Ishikawa → TRIZ → cascade, sans s'arrêter), pour
   chaque feature problématique, y compris celles que le panel vient de réserver.
   Le panel juge les **actions retenues**.
3. **Domaines** (`/solo-domaines`). Le panel juge chaque thème. Signale le
   persona qu'**aucun** thème ne sert : c'est un trou du découpage.
4. **Priorités** : rien à écrire. Vérifie que les quick wins servent d'abord les
   personas les plus lourds. Sinon, c'est l'`impact` des actions qui est faux :
   corrige-le dans le How-How et dis-le dans l'avis (treemap How-How).
5. **Workflow** (`/solo-workflow`), un par thème. Le panel juge les étapes que
   **fait un humain** : peut-il ou peut-elle vraiment les faire, là où il ou elle
   est ?
6. **Technologie** (`/solo-techno`). Le panel juge les choix qui touchent les
   utilisateurs : hors ligne, coût de la data, appareils, langue, paiement.

**Quand t'arrêter pour demander à l'humain** (sinon, enchaîne sans attendre) :
- le panel est partagé sans majorité pondérée sur un élément structurant ;
- un rejet viderait un thème entier ou retirerait la promesse de la fiche ;
- un persona de preuve A rejette ce que `CLAUDE.md` ou `.solo/fiche.md` présente
  comme indispensable.

Dans ces cas, montre la carte de décision (élément, avis pour, avis contre,
champs cités) et attends sa réponse.

## Fin

Résume : par étape, le nombre d'éléments adoptés, réservés et rejetés ; les
personas les moins servis ; les avis `[INFÉRENCE]` à vérifier sur le terrain.
Termine par les catégories à « Synchroniser » : `idee` et `audit`.

Ne touche qu'à `.solo/idee/` et `.solo/audit/ideation-<nom>-personas.md`.
Jamais aux personas.

Nom de l'idéation (+ idée / système de référence à explorer) : $ARGUMENTS

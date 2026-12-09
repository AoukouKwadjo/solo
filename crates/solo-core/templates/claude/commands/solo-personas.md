Construis les **personas** du projet à partir d'une **collecte terrain en ligne**,
et écris-les dans `.solo/personas/<corpus>.md` (un fichier = un corpus). Commande
**atomique** ; elle alimente les onglets **Persona › Personas** et **Couverture**.

## 0. Réutiliser avant de produire

Cherche d'abord des personas existants : `.solo/personas/*.md`, `reports/*ersona*`,
`docs/**/*ersona*`, `research_notes/*ersona*/`.

- **Ils existent et sont sourcés** → ne les régénère pas, ne les reformule pas,
  **n'en change pas un mot**. Ils ont été validés ; Solo les affiche déjà tels
  quels (il lit `reports/` sans qu'on les copie). Dis-le et arrête-toi, sauf si
  `$ARGUMENTS` demande explicitement une nouvelle version.
- **Ils n'existent pas, ou ne reposent sur rien de réel** → collecte (§1).

## 1. Règle de construction — non négociable

**Les personas décrivent le terrain, pas le produit.** Aucune information sur
l'application (ses fonctions, ses écrans, son modèle de données, ses rôles, ses
plans) ne sert à choisir, exclure ou décrire un persona. Un persona tiré du code
confirme le code ; il ne sert à rien. La confrontation avec l'application est une
étape séparée (`/analyse-personas`), faite seulement si on la demande.

Du projet, tu ne lis que **le domaine et le marché** : `CLAUDE.md`, le README,
`.solo/fiche.md` — pour savoir de quel métier, de quel pays, de quelle monnaie on
parle. Rien d'autre.

## 2. Collecter

Si le skill `deep-research` est disponible, utilise-le ; sinon WebSearch/WebFetch.
Découpe en sujets indépendants (adapte les mots au domaine) :

1. **Qui fait quoi, et combien** : la structure réelle du secteur (recensements,
   FAO, instituts statistiques, organisations professionnelles). Les acteurs **les
   plus nombreux ont leur persona**, même s'ils n'achètent rien et ne lisent pas.
2. **Rôles et quotidiens** : chaque métier autour de l'activité (décideur,
   opérationnel, argent, terrain, technicien, client final, financeur).
3. **Douleurs chiffrées** : montants, délais, fréquences — avec l'année.
4. **Maturité numérique** : équipement, connectivité, coût de la data, moyens de
   paiement, outils réellement utilisés (souvent WhatsApp, Excel, le cahier).
5. **Argent et obligations** : qui paie, comment, fiscalité, crédit.

Une URL par chiffre. Notes dans `research_notes/<corpus>/` (dont `sources.md`,
datées et cotées), pour qu'une prochaine collecte les réutilise.

## 3. Construire l'échantillon — puis vérifier qu'il n'est pas biaisé

1. Pars de **qui fait quoi** (poids réel), puis ajoute les acteurs où l'argent et
   les salariés se concentrent, ceux qui **entrent** dans le métier et ceux qui
   **entourent** l'acteur principal.
2. Vérifie la couverture des dimensions qui font varier un persona : genre, âge,
   langue, lecture, lieu, taille, expérience, contraintes (insécurité, saisons…).
   Un échantillon qui ne garde qu'une sorte d'acteur est biaisé : élargis-le.
3. Autant de personas qu'il faut pour couvrir le terrain (souvent 7 à 16).

## 4. Écrire `.solo/personas/<corpus>.md`

Front-matter : `titre`, `version`, `date: AAAA-MM-JJ`, `sources:
research_notes/<corpus>/sources.md`. Puis **en markdown** (Solo en reconnaît la
structure — respecte-la) :

```md
# <titre du corpus>

Version N — date. Sources : `research_notes/<corpus>/sources.md`.

## 1. Règle de construction
(terrain seulement ; niveaux de preuve A/B/C ; citations réelles ou illustratives ;
étiquettes [ANCIEN] [NON VÉRIFIÉ] [INFÉRENCE])

## 2. Qui fait quoi : le poids réel
(tableau sourcé)

## 3. L'échantillon et sa couverture
(un tableau : persona × dimensions × niveau de preuve, puis une phrase de couverture)

## 4. Les fiches

### <Groupe, ex. « Élevage familial et pastoral »>

#### P1 — <Prénom>, <rôle en quelques mots> · preuve A

**En une phrase** : …

- **Situation** : …
- **Ce qu'il ou elle cherche** : …
- **Douleurs** :
  - … (chiffré, sourcé)
- **Comment il ou elle fait aujourd'hui** : …
- **Qui décide** : …
- **Contraintes** : …
- **À qui il ou elle fait confiance** : …
- **Moments clés de l'année** : …
- **Une bonne année** : …
- **Citations** : réelle (source, date) ou illustrative (signalée)
- **À valider** : …

## 5. Constats transverses (terrain uniquement)
## 6. Biais restants et confiance
## 7. Validation sur le terrain
```

Ce que Solo lit : le titre `#`, les sections `##` sans fiche (onglet Couverture),
et chaque titre **`P<n>` + tiret** comme une fiche — nom avant la première
virgule, niveau après `· preuve`, regroupement par le titre de niveau supérieur,
« En une phrase » comme résumé, les puces `**Champ** :` comme champs, « À valider »
dans la liste de validation. Les codes `P<n>` sont **stables** : les analyses les
citent.

N'invente ni statistique ni citation réelle. S'il manque un chiffre, dis-le. Un
persona sans source directe est niveau **C** et se signale « à valider ».

Ne touche qu'à `.solo/personas/` et `research_notes/<corpus>/`. Termine par : le
nombre de personas, la couverture, les personas de niveau C, et la suite proposée
(`/analyse-personas`, qui réutilisera ces fiches **sans les modifier**).

Corpus (nom du fichier) et domaine à étudier : $ARGUMENTS

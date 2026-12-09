# {{nom}} — projet géré par Solo

- **Type** : {{type}}
- **Chemin** : {{chemin}}

{{description}}

## Connaissance du projet

La connaissance structurée vit dans `.solo/` (`fiche.md`, et les dossiers `git/`, `db/`,
`script/`, `architecture/`, `stack/`, `activite/`, `idee/`, `personas/`, `diagramme/`,
`notes/`, `assets/`). Maintiens ces fichiers à jour : Solo les ingère pour piloter le projet.

**`.solo/notes/`** : les notes que la personne écrit dans Solo, pour toi. Lis-les en
début de session ; réponds-y à la suite dans le fichier si elles posent une question.
Pour citer un élément de connaissance dans n'importe quel texte : **`[[code]]`**.
Les composants d'une note portent un identifiant (`code: stx1`, `sdx1`…) :
garde-le tel quel, et nomme le bloc par lui dans tes réponses.

**Solo écrit aussi dans `.solo/`** (depuis l'app, téléphone compris) : `fiche.md`,
`acces.md`, `script/*.md`, `notes/`. **Relis un fichier juste avant de le
réécrire**, garde ce que la personne y a ajouté, ne change jamais un `code`
existant (contrat, « Ce que Solo écrit aussi »).

**Commandes** (`.claude/commands/`) — une **atomique** par onglet de Solo, et des
**composées** qui les enchaînent :

| Composée | Enchaîne |
|---|---|
| `/solo-maj` | celles que le changement concerne : `/solo-fiche`, `/solo-lancement`, `/solo-mcd`, `/solo-secrets`, `/solo-acces`, `/solo-activite`… |
| `/solo-ideation` | `/solo-mindmap` → `/solo-howhow` → `/solo-domaines` → `/solo-workflow` → `/solo-techno` → `/solo-diagrammes` |
| `/solo-howhow` | `/solo-ishikawa` → `/solo-triz` → cascade How-How (sans s'arrêter) |
| `/solo-ideation-personas` | la même chaîne que `/solo-ideation`, chaque étape **jugée par les personas** et corrigée avant la suivante ; avis dans `.solo/audit/ideation-<nom>-personas.md` |
| `/solo-diagrammes` | `/solo-mcd` → `/solo-cas-utilisation` → `/solo-sequence` → `/solo-mct` |

`/solo-personas` construit les personas **depuis le terrain, jamais depuis l'app** ;
`/analyse-personas` (skill global) les réutilise ensuite **sans les modifier**.

**Efficacité** : l'ingestion est **par fichier** (ré-écrire un fichier le remplace).
Quand tu changes le projet, mets à jour **uniquement le(s) fichier(s) `.solo/`
concerné(s)** (cf. la procédure §4), jamais tout le dossier.

Format exact (où + comment écrire) : **`.claude/design/solo-contract.md`**.
Conventions : `.claude/rules/solo.md`.

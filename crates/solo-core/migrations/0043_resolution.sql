-- La résolution gardée — tâche `intra-resolution-gardee`.
--
-- « Résoudre le contexte global **une fois** et conserver le résultat ; ne
-- recalculer que le contexte local, à l'ouverture d'un projet ; n'instancier que
-- des feuilles lorsque la sélection change. »
--
-- ## Trois vitesses, trois traitements
--
-- | ce qui change | à quelle fréquence | ce qu'on paie |
-- |---|---|---|
-- | contexte **global** | rarement, par décision humaine | une résolution, gardée ici |
-- | contexte **local** | à l'ouverture d'un projet | une résolution, gardée ici et oubliée à l'ouverture |
-- | **sélection** | à chaque geste | **rien** — une fonction pure sur un arbre déjà calculé |
--
-- La troisième ligne est celle qui rend la tâche gratuite, et elle est un cadeau
-- de `intra-selection-etanche` : puisque la topologie ne dépend pas de la
-- sélection, **un seul arbre sert toutes les sélections**. La clé de cache ne
-- porte donc aucun critère.
--
-- > « Solo est fait pour un développeur seul sans moyens : une interface qui
-- > délibère à chaque image est inutilisable, quelles que soient les qualités de
-- > sa délibération. »
--
-- ## L'invalidation, et pourquoi ce n'est pas une date
--
-- `empreinte` résume l'état des déclarations qui ont servi au calcul — leur
-- nombre et leur dernière modification. Si elle change, l'arbre est refait.
--
-- Une durée de validité aurait été plus simple et fausse dans les deux sens :
-- trop courte elle repaie pour rien, trop longue elle sert un écran périmé. Le
-- dépôt a déjà tranché ce débat en S30 — la fraîcheur se déclare **relative à ce
-- dont la valeur dépend**, pas en secondes.
--
-- ## Ce que la table ne garde pas
--
-- Aucune sélection, aucune donnée d'affichage. L'arbre gardé est une **suite de
-- noms de cibles et de coûts** : ce que le cœur a décidé, jamais ce que le
-- client affichera. Garder du contenu ferait de cette table un second magasin,
-- avec sa propre péremption à gérer.

CREATE TABLE resolution (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    -- `global` ou `local` : la vitesse à laquelle cette ligne est oubliée.
    vitesse    VARCHAR(8) NOT NULL CHECK (vitesse IN ('global', 'local')),
    -- Ce que la résolution identifie : un groupe pour le global, un projet pour
    -- le local. Opaque ici — c'est l'appelant qui la compose.
    cle        VARCHAR(400) NOT NULL,
    -- L'arbre solution, sérialisé. Aucune sélection dedans.
    arbre      TEXT NOT NULL,
    -- L'état des déclarations au moment du calcul. Différent = refaire.
    empreinte  VARCHAR(120) NOT NULL,
    calcule_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_resolution_cle ON resolution(vitesse, cle);

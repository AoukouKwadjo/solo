-- Mesure d'usage, de fiabilité et de coût réel — tâche `archi-mesure-fiabilite`.
--
-- « Compter, pour chaque déclaration, ses exécutions, ses aboutissements, ses
-- échecs et son coût constaté. Choisir entre deux fournisseurs redevient la
-- comparaison de **deux nombres mesurés**, ce qui corrige silencieusement les
-- coûts supposés écrits à la main. »
--
-- ## Ce que cette table N'EST PAS
--
-- Ce n'est pas un journal : une exécution n'y laisse pas de ligne, elle
-- **incrémente** celle de sa déclaration. L'idéation prévient (`archi-
-- observations-perf`) que « le journal, voyant passer tout le trafic, ne doit
-- pas devenir le goulot qu'il est chargé d'observer » — une ligne par exécution
-- ferait exactement cela. Quatre compteurs suffisent à comparer deux voies.
--
-- Conséquence assumée : on ne saura jamais *quand* une exécution a été lente,
-- seulement que la moyenne l'est. Détecter une dégradation dans le temps est
-- une autre tâche (`archi-observations-perf`), et elle aura besoin d'autre chose
-- que de ces compteurs.
--
-- ## Pourquoi une ligne par déclaration, et non par projet
--
-- C'est la **déclaration** qu'on mesure, pas son usage ici. Compter par projet
-- fragmenterait l'échantillon : quarante projets, quarante mesures de cinq
-- exécutions, et jamais assez d'observations pour que le nombre vaille mieux
-- que la supposition qu'il corrige.

CREATE TABLE mesure (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    uid     VARCHAR(32) NOT NULL,
    -- Ce qu'on mesure : `recette` ou `fournisseur`. Deux genres, parce que ce
    -- sont les deux seules déclarations qu'on *exécute*.
    genre   VARCHAR(32) NOT NULL,
    -- Le code de la recette, ou l'`uid` du fournisseur. Un `uid` parce qu'une
    -- voie n'a pas de nom : elle est identifiée par (concept, genre, cible,
    -- portée), ce qui ne tient pas dans une colonne lisible.
    sujet   VARCHAR(190) NOT NULL,

    -- Les quatre nombres demandés par l'idéation.
    executions     INTEGER NOT NULL DEFAULT 0,
    aboutissements INTEGER NOT NULL DEFAULT 0,
    echecs         INTEGER NOT NULL DEFAULT 0,
    -- Le temps cumulé, en millisecondes. Le coût constaté n'est PAS stocké : il
    -- se dérive (durée / aboutissements). Stocker une moyenne obligerait à la
    -- recalculer à chaque écriture, et à la corriger si la règle change.
    duree_totale_ms INTEGER NOT NULL DEFAULT 0,

    premier_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    dernier_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),

    CHECK (executions >= 0),
    CHECK (aboutissements >= 0),
    CHECK (echecs >= 0),
    CHECK (duree_totale_ms >= 0)
);

-- Une déclaration, une ligne. L'unicité est ce qui fait de cette table un
-- compteur plutôt qu'un historique.
CREATE UNIQUE INDEX idx_mesure_unique ON mesure(genre, sujet);
CREATE UNIQUE INDEX idx_mesure_uid    ON mesure(uid);

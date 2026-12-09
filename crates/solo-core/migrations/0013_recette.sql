-- Recettes et mémoire — tâche d'idéation `archi-recette`.
--
-- « Formaliser un enchaînement nommé qui énumère à l'avance ce dont il a besoin
-- et ce qu'il produit. C'est ce qui rend l'absence d'une information
-- **constatable par simple comparaison**, sans qu'aucune compréhension
-- n'intervienne. »
--
-- Trois tables, et une seule idée : pour constater un manque sans comprendre,
-- il faut deux listes comparables — ce qu'une recette exige, et ce que Solo sait
-- déjà. La soustraction fait le reste.
--
-- Ce qui n'est PAS ici : l'enchaînement exécutable. Une recette compose des
-- **verbes**, et le registre fermé de verbes est une autre tâche
-- (`archi-registre-verbes`). Modéliser une exécution avant de savoir ce qu'on a
-- le droit d'exécuter reviendrait à laisser une déclaration décrire du code
-- arbitraire — exactement ce que ce registre existe pour empêcher.

CREATE TABLE recette (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    code        VARCHAR(64) NOT NULL,
    libelle     VARCHAR(190),
    description TEXT,
    -- Le concept produit. Déclaré en vocabulaire contrôlé, faute de quoi la
    -- recette serait **invisible** à l'arbitrage : personne ne pourrait la
    -- trouver en cherchant qui sait livrer tel ingrédient
    -- (cf. `archi-recette-fournisseur`).
    produit     VARCHAR(64) NOT NULL,
    actif       INTEGER NOT NULL DEFAULT 1,
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_recette_code ON recette(code);
CREATE UNIQUE INDEX idx_recette_uid  ON recette(uid);
CREATE INDEX idx_recette_produit     ON recette(produit, actif);

-- Ce qu'une recette exige, énuméré **à l'avance**. Un ingrédient facultatif est
-- déclaré comme tel : son absence se constate sans empêcher de commencer.
CREATE TABLE recette_ingredient (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    recette_id BIGINT NOT NULL REFERENCES recette(id) ON DELETE CASCADE,
    concept    VARCHAR(64) NOT NULL,
    requis     INTEGER NOT NULL DEFAULT 1,
    ordre      BIGINT NOT NULL DEFAULT 0
);

CREATE UNIQUE INDEX idx_ingredient_unique ON recette_ingredient(recette_id, concept);

-- Ce que Solo sait déjà d'un projet, concept par concept. C'est la moitié
-- « présent » de la comparaison.
--
-- Une seule valeur par (projet, concept) : la mémoire n'est pas un journal, et
-- deux valeurs pour la même question seraient deux réponses sans arbitre. Ce qui
-- **remplit** cette table — magasin, adaptateur, question posée, calcul — est la
-- tâche suivante (`archi-arbitrage-table`) ; ici, on ne fait que la lire et
-- permettre d'y écrire explicitement.
CREATE TABLE memoire (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uid       VARCHAR(32) NOT NULL,
    projet_id BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    concept   VARCHAR(64) NOT NULL,
    -- JSON : le type de valeur d'un concept n'est pas encore modélisé
    -- (cf. `archi-decl-concept`), et le typer sans consommateur qui le vérifie
    -- serait décoratif.
    valeur    TEXT NOT NULL,
    -- D'où vient cette valeur. Vocabulaire **ouvert**, comme la provenance des
    -- éléments (leçon du CHECK fermé de `ingestion.source`, migration 0009).
    origine   VARCHAR(32) NOT NULL DEFAULT 'saisie',
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_memoire_unique ON memoire(projet_id, concept);
CREATE UNIQUE INDEX idx_memoire_uid    ON memoire(uid);

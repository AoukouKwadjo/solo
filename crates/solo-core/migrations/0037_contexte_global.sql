-- Le contexte global et l'admission d'un module — tâches `intra-contexte-global`
-- et `intra-module-admission`.
--
-- « Déclarer, pour un groupe de projets, **comment organiser les données** :
-- quels modules graphiques existent, dans quel ordre, et ce que chacun prend en
-- charge. […] Sa qualité principale est de **changer rarement** — une
-- organisation qui change souvent n'organise rien. »
--
-- ## Pourquoi le critère d'admission est une colonne
--
-- La tâche `intra-module-admission` demande qu'un module sache répondre à une
-- question : **quel problème est plus facile à régler ici qu'ailleurs ?** Et
-- elle conclut : « un module qui ne sait pas y répondre n'existe pas ».
--
-- « N'existe pas » se traduit exactement par `NOT NULL` plus un `CHECK` non
-- vide. Un contrôle séparé — une fonction de validation, une revue — serait plus
-- souple et strictement inutile : ce qui n'est pas dans le schéma finit par être
-- contourné, et un catalogue se remplit toujours par de bonnes raisons locales.
--
-- Sans ce filtre :
--
--   « cent-trente-neuf commandes servies deviennent cent-trente-neuf écrans, et
--   l'interface épurée promise devient un catalogue. »
--
-- ## Deux tables, deux durées de vie
--
-- `module_graphique` est le **catalogue** : ce qui pourrait exister. Il ne
-- dépend d'aucun groupe et ne décide rien.
--
-- `contexte_global` est l'**organisation** : quels modules, dans quel ordre,
-- pour ce groupe-ci. C'est la seule des deux qui décide, et c'est elle qui doit
-- changer rarement — d'où `decide_le` et `motif`, qui la rendent traçable et
-- réversible (`intra-decision-conservee`).

CREATE TABLE module_graphique (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uid       VARCHAR(32) NOT NULL,
    code      VARCHAR(64) NOT NULL,
    titre     VARCHAR(190) NOT NULL,
    -- Nom d'icône Lucide. Opaque au cœur, comme la cible d'une vue : seul le
    -- client sait le relire.
    icone     VARCHAR(64) NOT NULL DEFAULT '',
    -- **Le critère d'admission.** Quel problème est plus facile à régler ici
    -- qu'ailleurs. Non nul, non vide : c'est toute la tâche.
    probleme  TEXT NOT NULL,
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (length(trim(code)) > 0),
    CHECK (length(trim(titre)) > 0),
    CHECK (length(trim(probleme)) > 0)
);

CREATE UNIQUE INDEX idx_module_graphique_code ON module_graphique(code);
CREATE UNIQUE INDEX idx_module_graphique_uid  ON module_graphique(uid);

CREATE TABLE contexte_global (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    groupe_id   BIGINT NOT NULL REFERENCES groupe_projet(id) ON DELETE CASCADE,
    module_code VARCHAR(64) NOT NULL REFERENCES module_graphique(code) ON DELETE CASCADE,
    -- La position en navigation basse. C'est le seul réglage de l'organisation,
    -- et c'est aussi le premier que l'observation d'usage contredira
    -- (`intra-pattern-organisation` : « un module qu'on ouvre systématiquement
    -- en premier alors qu'il est en dernier »).
    ordre       INTEGER NOT NULL DEFAULT 0,
    -- Quand et pourquoi ce module a été admis dans ce groupe. Une organisation
    -- qui change rarement doit pouvoir dire *quand* elle a changé, sinon elle
    -- n'est pas réversible — et une réorganisation irréversible est une
    -- réorganisation qu'on n'ose pas accepter.
    decide_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    motif       TEXT NOT NULL DEFAULT ''
);

CREATE UNIQUE INDEX idx_contexte_global_unique
    ON contexte_global(groupe_id, module_code);
CREATE INDEX idx_contexte_global_groupe ON contexte_global(groupe_id, ordre);

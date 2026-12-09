-- Le groupe de projets — tâche `intra-groupe-projet`.
--
-- « Définir ce qu'est un **groupe de projets** : l'ensemble de projets qui se
-- ressemblent assez pour partager une organisation. C'est la portée du contexte
-- global, et sans elle celui-ci n'a pas de sujet. »
--
-- ## Pourquoi ce n'est pas un dossier, et pas un tag
--
-- Le dépôt sait déjà ranger des projets : `dossier` (migration 0007, N-N via
-- `projet_dossier`) et `tag`. Aucun des deux ne convient, et pour la même
-- raison — ils changent **pour d'autres motifs**.
--
-- Un dossier se réorganise parce qu'on trie son bureau. Un tag s'ajoute parce
-- qu'on cherchait quelque chose la semaine dernière. Si l'organisation de
-- l'interface en dépendait, elle bougerait le jour où on range son bureau :
--
--   « Le déduire d'un type de projet ou d'une étiquette reviendrait à faire
--   dépendre l'organisation d'une donnée qui change pour d'autres raisons, et
--   une organisation qui bouge parce qu'on a ajouté un tag n'est pas une
--   organisation. »
--
-- Le groupe **se déclare**. C'est son seul mode d'existence, et c'est ce qui lui
-- donne la stabilité dont le contexte global a besoin pour n'être résolu qu'une
-- fois (`intra-resolution-gardee`).
--
-- ## Un projet dans plusieurs groupes ?
--
-- Non — et c'est la seule contrainte forte de cette migration. L'appartenance
-- est N-N dans sa **forme** (table de liaison) mais 1-N dans sa **règle** :
-- `idx_groupe_membre_projet` est UNIQUE sur `projet_id` seul.
--
-- Un projet appartenant à deux groupes aurait deux contextes globaux, donc deux
-- organisations, donc aucune. Ce serait la même erreur que celle qu'on répare :
-- une interface qui ne sait pas d'où elle tient sa forme.
--
-- Le rangement multiple reste possible, il vit dans `projet_dossier` et il ne
-- décide rien.

CREATE TABLE groupe_projet (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    -- Stable et lisible : c'est lui que le contexte global référence.
    code        VARCHAR(64) NOT NULL,
    nom         VARCHAR(190) NOT NULL,
    -- **Ce qui fait que ces projets se ressemblent.** Non nul et non vide : un
    -- groupe qui ne sait pas dire ce qui le rassemble ne rassemble rien, et son
    -- organisation n'aurait aucun critère pour être jugée juste ou fausse.
    ressemblance TEXT NOT NULL,
    ordre       INTEGER NOT NULL DEFAULT 0,
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (length(trim(code)) > 0),
    CHECK (length(trim(nom)) > 0),
    CHECK (length(trim(ressemblance)) > 0)
);

CREATE UNIQUE INDEX idx_groupe_projet_code ON groupe_projet(code);
CREATE UNIQUE INDEX idx_groupe_projet_uid  ON groupe_projet(uid);

CREATE TABLE groupe_projet_membre (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    groupe_id  BIGINT NOT NULL REFERENCES groupe_projet(id) ON DELETE CASCADE,
    projet_id  BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- Quand il a rejoint le groupe. Sert à `intra-decision-conservee` : une
    -- proposition d'organisation acceptée doit pouvoir dire depuis quand elle
    -- s'applique à ce projet.
    depuis_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- **Un projet, un groupe.** Contrainte portée par le schéma, donc impossible à
-- contourner depuis le code — c'est la discipline de S15, S25 et S54 : ce qui
-- doit être refusé l'est à l'écriture.
CREATE UNIQUE INDEX idx_groupe_membre_projet ON groupe_projet_membre(projet_id);
CREATE INDEX idx_groupe_membre_groupe ON groupe_projet_membre(groupe_id);

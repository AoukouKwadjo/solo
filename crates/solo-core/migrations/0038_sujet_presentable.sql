-- Le vocabulaire des sujets présentables — tâche `intra-sujet-vocabulaire`.
--
-- « Nommer, dans un vocabulaire contrôlé, **ce qu'il y a à montrer** : un type
-- d'élément de connaissance, une valeur de concept, l'état d'une recette, un
-- projet, une collection. La forme est celle qui sert déjà à l'analyse
-- d'impact — un genre et un code. »
--
-- ## Le préalable absolu
--
-- > « Tant qu'il n'existe pas de terme pour « la chose à montrer », le seul
-- > endroit capable de décider est celui qui connaît le type concret,
-- > c'est-à-dire le composant. Le branchement de quarante cas est le symptôme de
-- > ce manque, pas la maladie. »
--
-- C'est la seconde des deux racines du graphe `intrafassage`. Elle n'a aucun
-- prérequis, et toute la branche du routage en dépend.
--
-- ## Deux vocabulaires, deux politiques — encore
--
-- C'est exactement la distinction de S15 (`archi-concept-vocabulaire`), et pour
-- la même raison :
--
-- | ce qui est nommé | où | politique |
-- |---|---|---|
-- | le **genre** de sujet | `registre_entree`, registre `genre-sujet` | **ouvert** — un nouveau genre est de la donnée, pas du code relu |
-- | le **sujet** lui-même | cette table | **déclaré** — un sujet inconnu est refusé |
--
-- Pourquoi le sujet doit être déclaré plutôt que naître de son usage : une vue
-- désigne son sujet par son code. Si le code était libre, une faute de frappe
-- produirait une vue qui ne montre rien, sans erreur. C'est littéralement le
-- silence trouvé en S10 — **67 liens réels disparaissaient sans trace** — et la
-- parade est la même : refuser le code inconnu à l'écriture.
--
-- ## Ce que la table ne contient pas
--
-- Aucune donnée. Un sujet **nomme**, il ne porte rien : « l'état d'une recette »
-- est un sujet, la recette est ailleurs. C'est ce qui permet à deux vues très
-- différentes de montrer le même sujet sans se connaître.

CREATE TABLE sujet_presentable (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    -- Vérifié contre le registre `genre-sujet` à l'écriture, pas par un CHECK :
    -- le vocabulaire est ouvert, donc il ne peut pas vivre dans le schéma.
    genre       VARCHAR(64) NOT NULL,
    code        VARCHAR(120) NOT NULL,
    libelle     VARCHAR(190) NOT NULL,
    -- À quoi sert de montrer ça. Facultatif : contrairement au problème d'un
    -- module (`intra-module-admission`), un sujet ne décide rien — il nomme. Le
    -- filtre d'admission porte sur ce qui organise, pas sur ce qui est organisé.
    description TEXT NOT NULL DEFAULT '',
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (length(trim(genre)) > 0),
    CHECK (length(trim(code)) > 0),
    CHECK (length(trim(libelle)) > 0)
);

-- Le code est unique **dans tout le vocabulaire**, pas par genre : une vue le
-- désigne seul, sans dire de quel genre il est. Deux sujets homonymes de genres
-- différents rendraient cette désignation ambiguë.
CREATE UNIQUE INDEX idx_sujet_presentable_code ON sujet_presentable(code);
CREATE UNIQUE INDEX idx_sujet_presentable_uid  ON sujet_presentable(uid);
CREATE INDEX idx_sujet_presentable_genre ON sujet_presentable(genre, code);

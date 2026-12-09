-- Compter ce qui sert — tâche `intra-observation-usage`.
--
-- « Compter, pour chaque module, page et composant : **ouvert**, **retenu**,
-- **abandonné**. Abandonné veut dire replié, quitté aussitôt, ou jamais regardé.
-- Trois compteurs par déclaration, incrémentés — jamais une ligne par
-- affichage. »
--
-- ## Pourquoi trois compteurs et pas un historique
--
-- C'est la remarque déjà faite pour la mesure d'exécution (S38) :
--
--   « ce qui observe tout le trafic ne doit pas devenir le goulot qu'il est
--   chargé d'observer. »
--
-- Une ligne par affichage, sur la machine d'un développeur seul, ferait grossir
-- la base à chaque coup d'œil. Trois entiers par déclaration ne grossissent
-- jamais. Ce qu'on perd — la séquence exacte — n'est pas ce que le thème
-- Évolution consomme : il cherche des **motifs**, pas des traces.
--
-- ## Sans ces compteurs
--
--   « un usage fréquent est indistinguable d'un usage rare, donc rien ne
--   justifie jamais un changement d'organisation — et l'organisation posée le
--   premier jour reste en place pour toujours, qu'elle soit juste ou non. »
--
-- ## La portée
--
-- `projet_id` nullable : NULL = compté sur tous les projets, ce qui sert au
-- contexte global ; renseigné = ce projet, ce qui sert au contexte local. Un
-- geste incrémente les deux — le global est la somme, mais on ne la recalcule
-- pas à chaque lecture.

CREATE TABLE usage (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    uid        VARCHAR(32) NOT NULL,
    -- `module` · `page` · `composant` · `vue`. Vocabulaire fermé dans le code :
    -- chaque niveau est une chose que le squelette rend.
    niveau     VARCHAR(16) NOT NULL
               CHECK (niveau IN ('module', 'page', 'composant', 'vue')),
    -- Le code de la chose comptée : `git`, `git/etat`, `branches`, ou l'uid
    -- d'une vue.
    cible      VARCHAR(190) NOT NULL,
    projet_id  BIGINT REFERENCES projet(id) ON DELETE CASCADE,

    ouvert     INTEGER NOT NULL DEFAULT 0,
    retenu     INTEGER NOT NULL DEFAULT 0,
    abandonne  INTEGER NOT NULL DEFAULT 0,

    premier_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    dernier_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),

    CHECK (ouvert >= 0),
    CHECK (retenu >= 0),
    CHECK (abandonne >= 0)
);

-- **Jamais une ligne par affichage** : une par (niveau, cible, portée).
CREATE UNIQUE INDEX idx_usage_unique ON usage(niveau, cible, COALESCE(projet_id, 0));
CREATE UNIQUE INDEX idx_usage_uid ON usage(uid);

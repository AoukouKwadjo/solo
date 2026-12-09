-- Questions et propositions — tâche d'idéation `archi-questions`.
--
-- « Afficher les questions et les propositions, recueillir les réponses et les
-- ranger. La réponse redevient une **source d'entrée ordinaire**, donc du
-- contexte pour la fois suivante. C'est la seule capacité qui ne se dégrade sur
-- aucun support. »
--
-- Cette dernière phrase est la raison d'être de la table : demander marche
-- partout — fenêtre, navigateur, téléphone — là où lancer une commande n'existe
-- que sur une machine. C'est donc la voie de secours universelle du circuit des
-- fournisseurs, et la seule qui mérite d'être persistée : une question posée
-- doit survivre à la fermeture de l'app, sinon elle sera reposée.

CREATE TABLE sollicitation (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uid       VARCHAR(32) NOT NULL,
    projet_id BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- Ce qu'on cherche, en vocabulaire contrôlé : une sollicitation vise un
    -- ingrédient, sinon la réponse n'aurait nulle part où être rangée.
    concept   VARCHAR(64) NOT NULL,
    -- La formulation montrée à l'humain.
    libelle   TEXT NOT NULL,
    -- `question` (on ne sait pas) ou `proposition` (on croit savoir, et on fait
    -- valider). La distinction est déjà dans l'idéation : « le réversible se
    -- propose là où le définitif se confirme ».
    genre     VARCHAR(16) NOT NULL DEFAULT 'question'
              CHECK (genre IN ('question', 'proposition')),
    -- Valeur pré-remplie d'une proposition (JSON), nulle pour une question.
    proposee  TEXT,
    statut    VARCHAR(16) NOT NULL DEFAULT 'ouverte'
              CHECK (statut IN ('ouverte', 'repondue', 'refusee')),
    reponse   TEXT,
    -- La recette qui a fait naître la demande, quand il y en a une. Sert à
    -- regrouper plusieurs manques d'une même recette (`archi-champs-sollicitation`).
    recette   VARCHAR(64),
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- **Au plus une question ouverte par (projet, concept).** Index partiel : les
-- questions répondues ou refusées s'accumulent librement (c'est l'historique),
-- mais on ne pose jamais deux fois la même question en même temps. Sans cette
-- contrainte, relancer une préparation empilerait les demandes — le meilleur
-- moyen de rendre la liste illisible, donc ignorée.
CREATE UNIQUE INDEX idx_sollicitation_ouverte
    ON sollicitation(projet_id, concept) WHERE statut = 'ouverte';
CREATE UNIQUE INDEX idx_sollicitation_uid ON sollicitation(uid);
CREATE INDEX idx_sollicitation_projet     ON sollicitation(projet_id, statut);

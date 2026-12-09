-- Proposer, avec sa portée — et garder la décision. Tâches
-- `intra-proposition-portee` et `intra-decision-conservee`.
--
-- « Présenter le changement d'organisation comme une **proposition**,
-- accompagnée de sa **portée** : ce projet seulement, ou tout le groupe.
-- L'utilisateur tranche, et c'est la seule chose qui modifie le contexte
-- global. »
--
-- « Conserver ce qui a été décidé, **et ce qui a été refusé**, avec la date et
-- le motif observé qui avait autorisé la proposition. Un refus non conservé se
-- repose à l'identique. »
--
-- ## Pourquoi une table et pas seulement la sollicitation
--
-- La sollicitation (S20) porte la question et sa réponse. Elle ne porte pas
-- **ce qui l'a autorisée** — le motif, son constat, ses nombres — ni ce qui a
-- été **appliqué**. Sans ça, revenir en arrière est impossible, et « une
-- réorganisation irréversible est une réorganisation qu'on n'ose pas
-- accepter ».
--
-- ## L'empreinte
--
-- `(genre du motif, cible)`. C'est ce qui rend « à l'identique » vérifiable : un
-- refus porte l'empreinte, et la même empreinte ne se repropose pas. Ce n'est
-- pas une durée de silence — un refus vaut jusqu'à ce que quelqu'un le rouvre.

CREATE TABLE proposition_organisation (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    uid              VARCHAR(32) NOT NULL,
    projet_id        BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- Le motif qui a autorisé : son genre et sa cible.
    genre_motif      VARCHAR(40) NOT NULL,
    cible            VARCHAR(190) NOT NULL,
    -- Le constat et ce qu'il autorisait, en toutes lettres, au moment de la
    -- proposition. Les compteurs bougeront ; ceci ne bouge pas.
    constat          TEXT NOT NULL,
    autorise         TEXT NOT NULL,
    -- La portée **proposée** par le motif.
    portee_proposee  VARCHAR(8) NOT NULL CHECK (portee_proposee IN ('projet', 'groupe')),
    -- La demande par laquelle la personne tranche.
    sollicitation_id BIGINT,
    statut           VARCHAR(12) NOT NULL DEFAULT 'proposee'
                     CHECK (statut IN ('proposee', 'acceptee', 'refusee')),
    -- La portée **décidée**, si acceptée. Peut différer de la proposée.
    portee_decidee   VARCHAR(8) CHECK (portee_decidee IN ('projet', 'groupe')),
    decide_le        VARCHAR(32),
    -- Ce qui a été fait, en toutes lettres — de quoi le défaire.
    applique         TEXT NOT NULL DEFAULT '',
    cree_le          VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_proposition_uid ON proposition_organisation(uid);
CREATE INDEX idx_proposition_empreinte
    ON proposition_organisation(projet_id, genre_motif, cible, statut);

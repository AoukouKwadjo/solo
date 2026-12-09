-- Seconde entrée de l'orchestrateur — tâche `archi-orchestrateur-journal`.
--
-- « Brancher l'orchestrateur existant sur le journal, à côté de la demande de
-- l'utilisateur. Y loger les **deux gardes en un seul exemplaire** : un élément
-- dérivé ne redéclenche rien, et **toute réaction conserve la trace de son
-- déclencheur**. **La réaction part en file, l'écriture n'attend jamais.** »
--
-- Cette table est la file. Elle existe pour une raison précise : une réaction
-- exécutée dans la foulée de l'écriture ferait attendre l'écriture — et ce
-- serait une attente qui grandit à mesure que le nombre de déclencheurs
-- augmente, c'est-à-dire au moment où l'outil devient utile.
--
-- `rang` est **la trace du déclencheur** : le rang de journal qui a provoqué la
-- réaction. Sans lui, on saurait qu'une recette a tourné toute seule sans jamais
-- pouvoir dire pourquoi — le genre de comportement qui fait désinstaller un
-- outil.

CREATE TABLE reaction (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    projet_id   BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- La recette à dérouler.
    recette     VARCHAR(64) NOT NULL,
    -- Le déclencheur qui l'a demandée (`archi-declencheur`, S29).
    declencheur VARCHAR(64) NOT NULL,
    -- La phrase qu'on veut lire : « parce que … ».
    parce_que   TEXT NOT NULL,
    -- La trace : le rang de journal et le sujet qui ont provoqué la réaction.
    rang        INTEGER NOT NULL,
    sujet       VARCHAR(190) NOT NULL DEFAULT '',
    statut      VARCHAR(16) NOT NULL DEFAULT 'en-attente'
                CHECK (statut IN ('en-attente', 'faite', 'abandonnee')),
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- **L'idempotence de la réaction.** Le curseur d'un abonné n'avance que sur
-- accusé (S45) : le même rang peut donc être relu plusieurs fois, et la même
-- réaction serait déposée autant de fois. Une par (projet, recette, rang).
CREATE UNIQUE INDEX idx_reaction_unique ON reaction(projet_id, recette, rang);
CREATE UNIQUE INDEX idx_reaction_uid    ON reaction(uid);
CREATE INDEX idx_reaction_attente       ON reaction(statut, id);

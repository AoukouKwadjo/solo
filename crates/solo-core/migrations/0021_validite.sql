-- Durée de validité déclarée par concept — tâche d'idéation `archi-fraicheur`.
--
-- « Faire déclarer à chaque concept sa propre durée de validité, et la faire
-- respecter par l'arbitrage : un ingrédient présent en mémoire mais **périmé est
-- traité exactement comme absent**. Deux raffinements déterministes complètent
-- l'action — la validité peut être **relative à d'autres éléments** plutôt qu'à
-- une durée, et la péremption est **présentée plutôt que subie**, pour ne pas
-- payer un calcul dont personne n'avait besoin. »
--
-- Table à part plutôt qu'une colonne sur `registre_entree` : la validité ne
-- concerne que les concepts, alors que le registre porte cinq vocabulaires. Une
-- colonne vide pour quatre d'entre eux serait une invitation à s'en servir pour
-- autre chose.

CREATE TABLE validite (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    uid     VARCHAR(32) NOT NULL,
    concept VARCHAR(64) NOT NULL,
    -- Combien de temps la valeur reste vraie. NULL = pas de limite de durée.
    duree_secondes BIGINT,
    -- Ou : la valeur périme quand **ce concept-là** est mis à jour après elle.
    -- Un script de lancement périme quand la commande de lancement change, sans
    -- qu'aucune durée n'ait de sens.
    relative_a VARCHAR(64),
    cree_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    -- Au moins une des deux règles, sinon la ligne ne dit rien.
    CHECK (duree_secondes IS NOT NULL OR relative_a IS NOT NULL)
);

CREATE UNIQUE INDEX idx_validite_concept ON validite(concept);
CREATE UNIQUE INDEX idx_validite_uid     ON validite(uid);

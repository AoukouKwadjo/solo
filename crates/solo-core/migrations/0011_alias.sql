-- Table de correspondance « code lisible → identifiant interne »
-- Tâche d'idéation `archi-id-alias`.
--
-- « Résoudre à l'entrée, en un seul endroit connu, les désignations lisibles
-- vers les identifiants internes. Les fichiers écrits à la main restent
-- inchangés, les relations continuent de se référencer par code. »
--
-- Ce qui existait à la place : une `HashMap<cle, id>` reconstruite à la volée
-- dans `resoudre_relations`, invisible depuis partout ailleurs. Trois défauts,
-- tous silencieux — un code dupliqué était arbitré par l'ordre d'itération, un
-- code inconnu disparaissait sans trace, et rien ne permettait de savoir, de
-- l'extérieur, quelles désignations le projet connaissait.
--
-- La cible est `element_uid` et non `element_id` : depuis `archi-id-interne`,
-- c'est `uid` qui porte l'identité et qui voyagera entre les magasins. Un
-- compteur local n'aurait aucun sens dans une table de correspondance destinée
-- à être synchronisée.

CREATE TABLE alias (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uid         VARCHAR(32) NOT NULL,
    projet_id   BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- La désignation telle qu'elle est écrite à la main dans `.solo/`.
    code        VARCHAR(190) NOT NULL,
    -- L'identité visée. CASCADE : un élément supprimé emporte sa désignation,
    -- sinon la table promettrait des résolutions vers le vide.
    element_uid VARCHAR(32) NOT NULL
                  REFERENCES element_connaissance(uid) ON DELETE CASCADE,
    cree_le     VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le      VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- Une désignation ne vaut que dans son projet : deux projets peuvent employer
-- le même mot pour deux choses différentes, et c'est normal.
CREATE UNIQUE INDEX idx_alias_code    ON alias(projet_id, code);
CREATE UNIQUE INDEX idx_alias_uid     ON alias(uid);
CREATE INDEX        idx_alias_element ON alias(element_uid);

-- Rattrapage des éléments déjà ingérés. Sans lui, la résolution des relations
-- ne rendrait plus rien tant qu'un projet n'aurait pas été ré-ingéré : le
-- déplacement de la correspondance serait une régression silencieuse.
--
-- `GROUP BY` retient une ligne par (projet, code) quand plusieurs éléments
-- partagent la même désignation. C'est exactement l'arbitrage arbitraire que
-- faisait l'ancienne `HashMap`, et c'est le sujet de la tâche suivante
-- (`archi-id-validation`) : le signaler au lieu de le subir.
INSERT INTO alias (uid, projet_id, code, element_uid)
SELECT lower(hex(randomblob(16))), e.projet_id, e.cle, MIN(e.uid)
FROM element_connaissance e
WHERE e.cle IS NOT NULL AND trim(e.cle) <> ''
GROUP BY e.projet_id, e.cle;

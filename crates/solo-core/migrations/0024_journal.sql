-- Journal des transitions — tâche d'idéation `archi-magasin-contrat`.
--
-- Le contrat de magasin exige **trois** choses, pas une de plus : porter des
-- éléments canoniques, les retrouver filtrés, et **tenir un journal des
-- transitions**. Cette table est la troisième.
--
-- Le journal servira quatre fois (idéation `architecture-noyau`) : réconcilier
-- deux répliques, notifier les couches hautes, déclencher des recettes, et
-- ingérer de façon incrémentale. Il est construit ici pour la première.
--
-- `rang` est un compteur **monotone par magasin** : c'est ce qui permet à un
-- lecteur de dire « donne-moi ce qui a changé depuis 47 » sans horloge et sans
-- se fier aux dates, qui ne sont pas comparables entre deux machines.

CREATE TABLE journal (
    rang    INTEGER PRIMARY KEY AUTOINCREMENT,
    uid     VARCHAR(32) NOT NULL,
    -- Ce qui s'est passé : `element-porte`, `element-retire`, …
    quoi    VARCHAR(32) NOT NULL,
    -- Sur quoi (l'uid de l'élément concerné, en général).
    sujet   VARCHAR(190) NOT NULL,
    -- De quoi comprendre sans rouvrir la ligne d'origine.
    detail  TEXT NOT NULL DEFAULT '',
    quand   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_journal_uid ON journal(uid);
CREATE INDEX idx_journal_quoi       ON journal(quoi, rang);

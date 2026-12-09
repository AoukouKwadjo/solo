-- Identifiant interne immuable — tâche d'idéation `archi-id-interne`.
--
-- Chaque élément reçoit, à son entrée, un identifiant opaque qui ne dépend ni
-- de son emplacement, ni d'un compteur local au magasin. `id` reste la clé
-- primaire technique (jointures, index) ; `uid` porte l'identité, et c'est lui
-- qui survivra au passage d'un magasin à l'autre.
--
-- Les garanties ne sont pas seulement des intentions : trois d'entre elles sont
-- tenues par le moteur lui-même (unicité, présence obligatoire, immuabilité).
-- Une règle qu'on peut contourner par un `UPDATE` distrait n'est pas une règle.

ALTER TABLE element_connaissance ADD COLUMN uid VARCHAR(32);
ALTER TABLE projet              ADD COLUMN uid VARCHAR(32);

-- Rattrapage des lignes déjà présentes. `randomblob` est la source d'aléa de
-- SQLite : chaque magasin fabrique les siens, ce qui est correct — ces lignes
-- existaient avant que l'identité ne soit un concept.
UPDATE element_connaissance SET uid = lower(hex(randomblob(16))) WHERE uid IS NULL;
UPDATE projet               SET uid = lower(hex(randomblob(16))) WHERE uid IS NULL;

CREATE UNIQUE INDEX idx_element_uid ON element_connaissance(uid);
CREATE UNIQUE INDEX idx_projet_uid  ON projet(uid);

-- SQLite ne sait pas ajouter une contrainte NOT NULL à une colonne existante
-- sans reconstruire la table. Un déclencheur fait mieux : il refuse l'insertion
-- ET dit pourquoi, au lieu de laisser passer une ligne sans identité.
CREATE TRIGGER element_uid_obligatoire
BEFORE INSERT ON element_connaissance
WHEN new.uid IS NULL OR new.uid = ''
BEGIN
    SELECT RAISE(ABORT, 'element_connaissance.uid est obligatoire : un élément reçoit son identité en entrant');
END;

CREATE TRIGGER projet_uid_obligatoire
BEFORE INSERT ON projet
WHEN new.uid IS NULL OR new.uid = ''
BEGIN
    SELECT RAISE(ABORT, 'projet.uid est obligatoire : un projet reçoit son identité en entrant');
END;

-- Immuable : une ré-ingestion met à jour la valeur d'un élément, jamais son
-- identité. Sans ce garde-fou, un `UPDATE` un peu large ferait silencieusement
-- d'un élément connu un élément inconnu pour tous les autres magasins.
CREATE TRIGGER element_uid_immuable
BEFORE UPDATE OF uid ON element_connaissance
WHEN old.uid IS NOT NULL AND new.uid IS NOT old.uid
BEGIN
    SELECT RAISE(ABORT, 'element_connaissance.uid est immuable');
END;

CREATE TRIGGER projet_uid_immuable
BEFORE UPDATE OF uid ON projet
WHEN old.uid IS NOT NULL AND new.uid IS NOT old.uid
BEGIN
    SELECT RAISE(ABORT, 'projet.uid est immuable');
END;

-- Les projets qu'un appareil jumelé a ouverts (2026-12-04).
--
-- La liste des projets montre, à côté du nom, l'icône des appareils où le projet
-- a été consulté. La copie hors ligne contient **tous** les projets : ce n'est
-- donc pas « ce que le téléphone garde » qui distingue un projet d'un autre,
-- c'est ce qu'on y a ouvert.
--
-- Une ligne par (appareil, projet), jamais une ligne par visite : `vu_le` est la
-- dernière, réécrite au plus une fois par minute. Révoquer un appareil le
-- retire de l'affichage (la jointure filtre `revoque_le`) sans effacer la trace ;
-- supprimer un projet ou un appareil emporte ses lignes.
CREATE TABLE appareil_projet (
    appareil_id INTEGER NOT NULL REFERENCES appareil(id) ON DELETE CASCADE,
    projet_id   INTEGER NOT NULL REFERENCES projet(id)   ON DELETE CASCADE,
    vu_le       VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (appareil_id, projet_id)
);

CREATE INDEX idx_appareil_projet_projet ON appareil_projet(projet_id);

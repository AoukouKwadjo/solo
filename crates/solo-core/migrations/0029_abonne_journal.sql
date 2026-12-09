-- Le journal comme canal d'observation — tâche `archi-journal-notification`.
--
-- « Permettre aux couches hautes de **demander au journal ce qui a changé depuis
-- leur dernier passage**, au lieu d'être appelées. Le magasin continue d'ignorer
-- que l'interface existe. »
--
-- Une ligne par lecteur, et son curseur. C'est tout ce qu'il faut pour renverser
-- le sens de l'appel : personne ne s'inscrit auprès du magasin, personne ne lui
-- passe de fonction à rappeler. Chacun vient demander, quand ça l'arrange, avec
-- son propre rang de départ.
--
-- Pourquoi ce n'est pas une liste d'auditeurs en mémoire : un curseur en mémoire
-- se perd au redémarrage, et le lecteur redemande alors tout depuis le début (ou
-- pire, repart de maintenant en croyant n'avoir rien manqué).
--
-- Le curseur n'avance **que sur accusé de réception** : un lecteur qui tombe
-- entre la lecture et le traitement retrouvera les mêmes événements. Mieux vaut
-- les revoir que les perdre — ils sont idempotents par construction (S42).

CREATE TABLE abonne (
    -- Le nom du lecteur : `interface`, `orchestrateur`, `ingestion`… Choisi par
    -- lui, opaque au magasin, qui ne saura jamais qui c'est.
    nom     VARCHAR(64) PRIMARY KEY,
    -- Le dernier rang **accusé**. Ce qui suit lui sera rendu.
    rang    INTEGER NOT NULL DEFAULT 0,
    cree_le VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (rang >= 0)
);

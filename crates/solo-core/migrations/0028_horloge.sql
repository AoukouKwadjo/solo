-- Compteur par magasin — tâche d'idéation `archi-sync-compteur`.
--
-- « Donner à chaque magasin **son propre compteur d'écritures** et comparer des
-- **ensembles plutôt que des dates**. Si l'un contient l'autre, la descendance
-- est établie **sans autorité centrale** ; sinon, la divergence est réelle et
-- mérite d'être signalée. »
--
-- Une seule table pour deux rôles, parce que ce sont deux vues de la même chose :
--
--   * la ligne `local = 1` est **l'identité de ce magasin-ci** — créée une fois,
--     jamais réattribuée, comme tout `uid` depuis `archi-id-interne` ;
--   * les autres lignes disent **jusqu'où on a lu** le journal des magasins
--     rencontrés.
--
-- L'ensemble forme l'horloge : « voici les écritures que je connais ». Comparer
-- deux horloges par inclusion répond sans arbitre, sans horodatage et sans que
-- personne n'ait à être le serveur.
--
-- Pourquoi pas des dates : deux machines n'ont pas la même heure, et celle qui
-- retarde perdrait toujours. Un rang est monotone **par magasin** (S36) et ne se
-- compare qu'à lui-même.

CREATE TABLE horloge (
    -- L'`uid` du magasin. Opaque, comme tous les autres.
    magasin VARCHAR(32) PRIMARY KEY,
    -- Le dernier rang de journal connu pour ce magasin.
    rang    INTEGER NOT NULL DEFAULT 0,
    -- 1 = c'est moi. Exactement une ligne le porte.
    local   INTEGER NOT NULL DEFAULT 0 CHECK (local IN (0, 1)),
    maj_le  VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (rang >= 0)
);

-- Un seul magasin local : deux identités locales rendraient la comparaison
-- fausse dans les deux sens.
CREATE UNIQUE INDEX idx_horloge_local ON horloge(local) WHERE local = 1;

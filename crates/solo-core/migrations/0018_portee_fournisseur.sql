-- Portée d'une voie — tâche d'idéation `archi-portee-cascade`.
--
-- « Embarquer le socle déclaratif dans le binaire et l'ingérer au premier
-- démarrage, comme les gabarits actuels. Un projet le **surcharge** depuis son
-- propre `.solo/` **sans le remplacer**, et ne peut en aucun cas y ajouter un
-- verbe. »
--
-- « Sans le remplacer » est la partie qui demande une colonne : il faut que les
-- deux déclarations coexistent, et que celle du projet l'emporte **pour ce
-- projet-là seulement**. Une simple redéclaration globale aurait écrasé la règle
-- pour tous les autres.
--
-- Ce qui reste global, et pourquoi :
--   - les **concepts** : un vocabulaire par projet, ce sont des synonymes qui
--     recommencent, exactement ce que `archi-concept-vocabulaire` empêche ;
--   - les **recettes** : leur intérêt est d'être réutilisées ailleurs ;
--   - les **verbes** : ils ne sont même pas en base (`archi-registre-verbes`).
-- Seule la **voie** — comment obtenir quelque chose ici — varie légitimement
-- d'un projet à l'autre.

-- NULL = déclaration du socle, valable partout. Sinon, la voie n'existe que
-- pour ce projet, et prime sur celle du socle pour le même (concept, genre).
ALTER TABLE fournisseur ADD COLUMN projet_id BIGINT REFERENCES projet(id) ON DELETE CASCADE;

-- L'unicité doit inclure la portée, sinon la voie d'un projet entrerait en
-- conflit avec celle du socle. SQLite ne sait pas modifier un index : on le
-- remplace.
--
-- Les deux `COALESCE` traitent la même cause : **en SQLite, deux NULL ne sont
-- pas égaux**, donc un index qui les laisse passer ne mord pas — la même voie
-- pourrait être déclarée deux fois à des coûts différents (constaté en S17), et
-- une voie de socle entrerait en conflit avec elle-même. On normalise donc
-- l'absence : `''` pour la cible, `0` pour la portée.
--
-- Pourquoi ici et pas dans la 0014 : cette migration-là **est déjà appliquée**
-- sur la base réelle. La modifier après coup fait échouer le démarrage sur un
-- « previously applied but has been modified » — une leçon payée comptant.
DROP INDEX idx_fournisseur_unique;
CREATE UNIQUE INDEX idx_fournisseur_unique
    ON fournisseur(concept, genre, COALESCE(cible, ''), COALESCE(projet_id, 0));

CREATE INDEX idx_fournisseur_portee ON fournisseur(concept, projet_id, actif);

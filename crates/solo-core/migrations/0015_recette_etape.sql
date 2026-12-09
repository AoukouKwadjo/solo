-- L'enchaînement d'une recette — tâches `archi-recette` et `archi-registre-verbes`.
--
-- `archi-recette` (S16) avait volontairement laissé l'enchaînement de côté :
-- « une recette compose des **verbes** », et le vocabulaire de verbes n'existait
-- pas. Modéliser une exécution avant de savoir ce qu'on a le droit d'exécuter
-- aurait laissé une déclaration porter du code arbitraire.
--
-- Le vocabulaire existe maintenant, et il est **fermé** (tableau `const` en
-- Rust, cf. `crate::verbe`). Une étape ne peut donc nommer qu'un verbe relu et
-- compilé — la colonne ci-dessous n'est pas une porte ouverte, c'est une
-- référence à une liste finie, vérifiée à l'écriture.

CREATE TABLE recette_etape (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    recette_id BIGINT NOT NULL REFERENCES recette(id) ON DELETE CASCADE,
    ordre      BIGINT NOT NULL DEFAULT 0,
    -- Un code du registre fermé de verbes. Aucune contrainte SQL ne peut le
    -- garantir (la liste vit dans le binaire) : la garantie est le refus à
    -- l'écriture, dans `recette::declarer`.
    verbe      VARCHAR(64) NOT NULL,
    -- Arguments de l'étape, en JSON. **Opaques au cœur** : seul celui qui
    -- exécute le verbe sait les lire, comme un repère de provenance.
    arguments  TEXT NOT NULL DEFAULT '{}'
);

CREATE UNIQUE INDEX idx_etape_ordre ON recette_etape(recette_id, ordre);

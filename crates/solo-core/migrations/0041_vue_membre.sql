-- Les morceaux d'une vue composée — tâche `intra-graphe-et-ou`.
--
-- « Résoudre un écran comme un **sous-arbre solution** d'un graphe ET/OU, et non
-- comme un chemin. Devant un sujet — nœud OU — plusieurs vues savent le montrer
-- et l'on en retient une. Devant un agencement — nœud ET — il faut tous ses
-- morceaux. »
--
-- ## Le graphe est biparti, et il l'est déjà
--
-- La bipartition ne demande **aucune table de nœuds**, parce que les deux sortes
-- de nœuds existent déjà :
--
--   * un **sujet** est un nœud OU — plusieurs vues savent le montrer, on en
--     retient une ;
--   * une **vue** est un nœud ET — elle a besoin de tous ses morceaux, et chaque
--     morceau est un sujet.
--
-- D'où une seule table d'arêtes, qui va toujours d'une vue vers un sujet. Un
-- sujet ne peut pas pointer vers un sujet, ni une vue vers une vue : c'est
-- impossible par la forme même de la table, pas par une vérification. « Une arête
-- fautive détectable à l'écriture » devient ici « une arête fautive
-- inexprimable ».
--
-- Une vue **sans** membre est une feuille : elle se rend seule. C'est le cas le
-- plus courant, et il ne coûte aucune ligne.
--
-- ## Ce que la table ne borne pas
--
-- Ni la profondeur, ni le nombre de résolutions. Ces deux bornes existent déjà —
-- `fournisseur::PROFONDEUR_MAX` (3) et `RESOLUTIONS_MAX` (12), posées par
-- `archi-escalier-garde` et `archi-borne-resolution` — et l'idéation demande
-- explicitement d'en hériter plutôt que d'en écrire de nouvelles. Une seconde
-- borne divergerait de la première exactement comme une seconde règle d'ordre.
--
-- Le cycle, lui, est refusé à l'écriture par le code : c'est la seule des trois
-- gardes qui ne peut pas être calculée sur une ligne isolée.

CREATE TABLE vue_membre (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    -- Le nœud ET. Référence par `uid` et non par `(sujet, genre, cible)` : une
    -- vue peut être corrigée sans que ses morceaux se détachent.
    vue_uid    VARCHAR(32) NOT NULL REFERENCES vue(uid) ON DELETE CASCADE,
    -- Le nœud OU dont elle a besoin.
    sujet_code VARCHAR(120) NOT NULL
               REFERENCES sujet_presentable(code) ON DELETE CASCADE,
    -- L'ordre d'apparition dans la vue composée. Déterministe : deux résolutions
    -- du même écran doivent produire les morceaux dans le même ordre.
    ordre      INTEGER NOT NULL DEFAULT 0,
    -- Un morceau **facultatif** peut manquer sans que la vue soit inutilisable :
    -- elle se rend alors sans lui. Un morceau obligatoire absent rend la vue
    -- irréalisable, et c'est une autre vue du même sujet qui sera retenue.
    obligatoire INTEGER NOT NULL DEFAULT 1,
    CHECK (obligatoire IN (0, 1))
);

-- Un même sujet ne figure qu'une fois dans une vue : deux fois voudrait dire
-- deux emplacements pour la même chose, ce qui n'a de sens qu'avec deux sujets.
CREATE UNIQUE INDEX idx_vue_membre_unique ON vue_membre(vue_uid, sujet_code);
CREATE INDEX idx_vue_membre_vue ON vue_membre(vue_uid, ordre);

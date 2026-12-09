-- Reprise après échec partiel — tâche d'idéation `archi-reprise`.
--
-- « Quand une recette composite échoue en cours de route, **conserver les
-- produits déjà obtenus**, les marquer comme acquis, et **signaler l'exécution
-- comme incomplète**. La reprise repart de l'étage manquant. **Ni tout jeter, ni
-- laisser croire à un succès.** »
--
-- ## Ce que cette table n'est PAS
--
-- Ce n'est pas l'état de la reprise. La reprise n'a besoin d'aucun état : les
-- produits déjà obtenus sont **en mémoire** (S16), donc les étages franchis sont
-- déjà satisfaits au tour suivant, et l'échelle recalculée repart d'elle-même de
-- l'étage manquant. C'est la propriété centrale de la session, et elle tient
-- parce que `memoire` était déjà là.
--
-- Cette table sert à l'autre moitié de la phrase : **ne pas laisser croire à un
-- succès**. Un compte rendu qui disparaît quand on ferme la fenêtre est un
-- compte rendu qui laisse croire. Elle est donc une trace, pas un mécanisme.
--
-- Un compte rendu par tentative : on ne remplace pas, on ajoute. Savoir qu'une
-- composition a échoué trois fois au même étage vaut infiniment plus que de
-- savoir qu'elle a échoué la dernière fois.

CREATE TABLE execution (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    uid             VARCHAR(32) NOT NULL,
    projet_id       BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    -- La recette visée — le sommet de l'échelle, pas les étages.
    recette         VARCHAR(64) NOT NULL,
    -- `complete` = le sommet a été atteint. `incomplete` = on s'est arrêté en
    -- chemin, et ce qui était sous l'étage manquant est acquis.
    statut          VARCHAR(16) NOT NULL
                    CHECK (statut IN ('complete', 'incomplete')),
    -- Combien d'étages ont abouti, sur combien l'échelle en comptait.
    etages_faits    INTEGER NOT NULL DEFAULT 0,
    etages_total    INTEGER NOT NULL DEFAULT 0,
    -- L'étage où ça s'est arrêté, NULL si tout est passé. C'est **là** que la
    -- reprise repartira — et le dire évite d'avoir à le déduire.
    etage_manquant  VARCHAR(64),
    -- Pourquoi ça s'est arrêté, en clair.
    parce_que       TEXT NOT NULL DEFAULT '',
    -- Les concepts obtenus et **conservés** au cours de cette tentative.
    acquis          TEXT NOT NULL DEFAULT '',
    cree_le         VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE UNIQUE INDEX idx_execution_uid  ON execution(uid);
CREATE INDEX idx_execution_projet      ON execution(projet_id, recette, id);
CREATE INDEX idx_execution_incompletes ON execution(statut, id);

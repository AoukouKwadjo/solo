-- Module invité chez un autre — tâche `intra-module-invite`.
--
-- « Permettre à un module d'intervenir dans le territoire d'un autre lorsque
-- l'orchestrateur constate un événement qui l'exige — une exécution restée
-- incomplète, une divergence entre deux machines, un quota franchi. Le
-- découpage en modules est un découpage de **responsabilité**, pas de
-- cloisonnement. »
--
-- ## Deux tables, comme `declencheur` et `reaction`
--
-- `invitation_regle` est la **déclaration** : quand telle condition d'état est
-- vraie, tel sujet apparaît en invité dans telle page. Le vocabulaire des
-- conditions est celui des déclencheurs (S29) — fermé, calculable, sans
-- interprétation. C'est le troisième usage du même crochet (déclencheurs,
-- opportunité des vues, invitations) : en écrire un second divergerait.
--
-- `invitation` est le **dépôt** : l'orchestrateur constate et dépose, il
-- n'affiche rien lui-même. Le squelette lit les invitations en attente à
-- l'assemblage, et les rend en appel à l'action — un invité dit qu'il y a
-- quelque chose à voir ailleurs, il ne s'installe pas.
--
-- ## Les deux gardes de S46, reprises telles quelles
--
-- 1. Une écriture d'origine dérivée ne réveille personne — sinon un module
--    invité par une recette réinviterait à chaque déroulement.
-- 2. Toute invitation garde le rang et le sujet qui l'ont provoquée. Une
--    intervention sans trace est une intervention qu'on ne peut pas expliquer.

CREATE TABLE invitation_regle (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    uid             VARCHAR(32) NOT NULL,
    code            VARCHAR(64) NOT NULL,
    libelle         VARCHAR(190) NOT NULL DEFAULT '',
    -- La condition d'état, vocabulaire de `declencheur::CONDITIONS`.
    condition       VARCHAR(32) NOT NULL,
    sujet_condition VARCHAR(190) NOT NULL,
    -- Le sujet qui s'invite.
    sujet_code      VARCHAR(120) NOT NULL
                    REFERENCES sujet_presentable(code) ON DELETE CASCADE,
    -- Chez qui.
    module_hote     VARCHAR(64) NOT NULL,
    page_hote       VARCHAR(64) NOT NULL,
    actif           INTEGER NOT NULL DEFAULT 1,
    cree_le         VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (length(trim(code)) > 0)
);
CREATE UNIQUE INDEX idx_invitation_regle_code ON invitation_regle(code);
CREATE UNIQUE INDEX idx_invitation_regle_uid  ON invitation_regle(uid);

CREATE TABLE invitation (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    uid       VARCHAR(32) NOT NULL,
    projet_id BIGINT NOT NULL REFERENCES projet(id) ON DELETE CASCADE,
    regle     VARCHAR(64) NOT NULL,
    parce_que TEXT NOT NULL,
    -- La trace : ce qui a réveillé l'orchestrateur.
    rang      INTEGER NOT NULL,
    sujet     VARCHAR(190) NOT NULL DEFAULT '',
    statut    VARCHAR(16) NOT NULL DEFAULT 'en-attente'
              CHECK (statut IN ('en-attente', 'vue', 'close')),
    cree_le   VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    maj_le    VARCHAR(32) NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
-- Une par (projet, règle, rang) : le même rang peut être relu (S45).
CREATE UNIQUE INDEX idx_invitation_unique ON invitation(projet_id, regle, rang);
CREATE UNIQUE INDEX idx_invitation_uid ON invitation(uid);

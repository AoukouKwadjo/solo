-- Champs déclarés d'une sollicitation — tâche `archi-champs-sollicitation`.
--
-- « Ajouter aux déclarations quatre drapeaux déterministes — reportable,
-- regroupable, moment opportun, réversible — et **conserver les refus**.
-- « Pas maintenant » cesse d'être un échec, plusieurs manques d'une même recette
-- ne produisent qu'une demande, le réversible se propose là où le définitif se
-- confirme, et la même question ne revient pas après un refus. »
--
-- Quatre drapeaux, quatre effets vérifiables — c'est ce qui les distingue d'une
-- politique : chacun se lit dans la déclaration et se constate dans le résultat,
-- sans qu'aucun jugement n'intervienne.

-- ── Sur la voie (qui déclare ce que demander coûte et comment) ───────────────

-- « Pas maintenant » est-il une réponse acceptable ? Vrai par défaut : reporter
-- doit être normal, sinon l'outil interrompt sans échappatoire.
ALTER TABLE fournisseur ADD COLUMN reportable INTEGER NOT NULL DEFAULT 1;

-- Cette demande peut-elle voyager avec les autres manques de la même recette ?
-- Vrai par défaut : trois interruptions valent bien plus que le triple d'une.
ALTER TABLE fournisseur ADD COLUMN regroupable INTEGER NOT NULL DEFAULT 1;

-- Moment où la question est opportune (`repos`, `execution`), NULL = n'importe
-- lequel. Reprend le vocabulaire de `archi-cout-attention` plutôt que d'inventer
-- un drapeau « peut attendre » qui laisserait la question « attendre quoi ? ».
ALTER TABLE fournisseur ADD COLUMN moment_opportun VARCHAR(16);

-- Ce qui suivra est-il défaisable ? Faux par défaut : on ne suppose jamais
-- qu'une action s'annule. Le réversible se **propose**, le définitif se
-- **confirme** — même distinction que `verbe.irreversible` (S18).
ALTER TABLE fournisseur ADD COLUMN reversible INTEGER NOT NULL DEFAULT 0;

-- ── Sur la demande (qui porte ce que la voie a déclaré) ─────────────────────

-- Les demandes nées du même passage et regroupables partagent ce code : c'est
-- ce qui fait « une demande » là où il y avait trois manques.
ALTER TABLE sollicitation ADD COLUMN groupe VARCHAR(32);
ALTER TABLE sollicitation ADD COLUMN reportable INTEGER NOT NULL DEFAULT 1;
ALTER TABLE sollicitation ADD COLUMN reversible INTEGER NOT NULL DEFAULT 0;

CREATE INDEX idx_sollicitation_groupe ON sollicitation(projet_id, groupe);

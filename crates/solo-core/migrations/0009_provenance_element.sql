-- Provenance portée par l'élément — tâche d'idéation `archi-id-provenance`.
--
-- La source et le repère d'origine deviennent des attributs **ordinaires** de
-- l'élément. Depuis `archi-id-interne`, l'identité est `uid` ; la provenance est
-- donc libre d'être une simple information, corrigible et changeante.
--
-- Deux choix qui comptent :
--
-- 1. `source` n'a **pas de CHECK**. La table `ingestion` en porte un, fermé sur
--    ('claude_mcp','manuel','scan') — et c'est lui qui obligeait le canal
--    « fichier » à s'enregistrer sous le nom `claude_mcp`, faute de place pour
--    la vérité. On ne reproduit pas l'erreur : une source inédite doit pouvoir
--    entrer sans migration.
-- 2. `repere_origine` est **facultatif**. Une saisie, une ligne de tableur ou
--    une entrée faite dans un navigateur n'ont pas de repère de type système ;
--    en exiger un réintroduirait la béquille qu'on retire.
--
-- La date d'entrée, elle, n'a pas besoin de colonne : `cree_le` la porte déjà —
-- une ré-ingestion passe par un UPDATE, qui ne la touche pas. Elle est exposée
-- sous le nom `entre_le` dans le modèle de lecture.

ALTER TABLE element_connaissance ADD COLUMN source VARCHAR(32) NOT NULL DEFAULT 'inconnue';
ALTER TABLE element_connaissance ADD COLUMN repere_origine TEXT;

-- Les lignes existantes viennent toutes de fichiers `.solo/` : c'est la seule
-- voie d'entrée qui ait jamais existé. Leur repère, en revanche, n'a pas été
-- conservé — on ne l'invente pas.
UPDATE element_connaissance SET source = 'fichier' WHERE source = 'inconnue';

CREATE INDEX idx_element_source ON element_connaissance(source);

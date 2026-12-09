-- Collection `notes` — module Documents › Notes (2026-12-03).
--
--   .solo/notes/<code>.md   → notes   (cle = code)
--
-- Sans elle, chaque note deviendrait un type à elle (`notes-reunion`), que
-- l'onglet ne saurait pas lister. Les notes n'entrent pourtant pas par la
-- synchronisation générique : elles ont la leur, à trois voies
-- (`projects/service/notes.rs`). La ligne sert à ce qu'un fichier relu par
-- quelque voie que ce soit garde le bon type.
INSERT OR IGNORE INTO registre_entree (uid, registre, code, libelle, ordre) VALUES
  (lower(hex(randomblob(16))), 'collection', 'notes', 'Notes', 160);

INSERT OR IGNORE INTO registre_entree (uid, registre, code, libelle, description, ordre) VALUES
  (lower(hex(randomblob(16))), 'module', 'documents', 'Documents',
   'Notes du projet, écrites dans Solo et partagées avec l''IA du projet par .solo/notes/', 160);

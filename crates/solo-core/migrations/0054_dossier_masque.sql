-- Le dossier « Masqué » (2026-12-04).
--
-- Un projet qu'on veut garder sans le voir : il n'est listé que dans ce
-- dossier — ni dans « Tous », ni dans ses autres dossiers. Le retirer de
-- « Masqué » le fait réapparaître là où il était rangé : rien n'est perdu.
--
-- C'est un dossier comme un autre (la relation `projet_dossier` suffit), à un
-- détail près : il appartient à Solo. `role` le désigne — jamais son nom, que
-- l'interface affiche et qu'un jour on traduira — et Solo refuse de le
-- renommer ou de le supprimer. L'index unique garantit qu'il n'y en a qu'un.
--
-- La corbeille, elle, n'est pas un dossier : c'est l'état `archive`, déjà
-- masqué partout (« Mettre à la corbeille » = archiver).
ALTER TABLE dossier ADD COLUMN role VARCHAR(16);

CREATE UNIQUE INDEX idx_dossier_role ON dossier(role) WHERE role IS NOT NULL;

INSERT INTO dossier (nom, role, ordre)
SELECT 'Masqué', 'masque', 1000000
WHERE NOT EXISTS (SELECT 1 FROM dossier WHERE role = 'masque');

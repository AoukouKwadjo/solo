// Publie Solo sur le dépôt public (GitHub), sans sa connaissance interne.
//
// Le dépôt de développement est privé (remote `origin`, GitLab) : il garde
// tout, dont l'histoire des sessions, les bilans, la feuille de route, les
// idéations, les accès et les règles écrites pour Claude Code. Le dépôt public
// (remote `public`) ne reçoit que le code — un dépôt git ne sait pas cacher une
// branche, d'où deux dépôts.
//
// Ce script fabrique un commit sur la branche locale `publique` : l'arbre de
// la révision publiée (HEAD par défaut), moins les chemins de EXCLUS. Il ne
// touche ni à l'index ni aux fichiers du dépôt (index temporaire). La branche
// `publique` a sa propre histoire, une publication par commit : aucun commit
// privé n'en est l'ancêtre, et le hook `pre-push` refuse d'envoyer au remote
// `public` ce qui n'en descend pas.
//
//   node scripts/publier.mjs                      fabrique le commit, n'envoie rien
//   node scripts/publier.mjs --depuis main        publie une autre révision
//   node scripts/publier.mjs --pousser            envoie `publique` sur public/main
//   node scripts/publier.mjs --pousser --etiquette v0.2.0
//                                                 et y pose l'étiquette de la release

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Ce qui ne sort jamais du dépôt privé. Un dossier exclut tout ce qu'il contient. */
const EXCLUS = [
  ".claude", // règles, commandes et notes de travail de Claude Code sur ce dépôt
  ".solo", // la connaissance de Solo sur lui-même : idéations, accès, notes, personas
  "research_notes",
  "CLAUDE.md",
  "ROADMAP.md",
];
const MOTIFS_EXCLUS = [/^bilans-[^/]*\.md$/];

/** Ce qui ne doit jamais apparaître dans l'arbre publié : le script s'arrête. */
const INTERDITS = [/(^|\/)\.env$/, /\.jks$/, /\.keystore$/, /(^|\/)key\.properties$/, /^\.solo\//];

const args = process.argv.slice(2);
const valeur = (nom) => {
  const i = args.indexOf(nom);
  return i >= 0 ? args[i + 1] : undefined;
};
const depuis = valeur("--depuis") ?? "HEAD";
const etiquette = valeur("--etiquette");
const pousser = args.includes("--pousser");

const git = (params, env) =>
  execFileSync("git", params, { encoding: "utf8", env: { ...process.env, ...env } }).trim();

const racine = git(["rev-parse", "--show-toplevel"]);
const index = join(git(["rev-parse", "--git-dir"]), "publique.index");
// Littéral : un nom de fichier qui contient « * » ou « [ » ne désigne rien d'autre que lui.
const env = { GIT_INDEX_FILE: index, GIT_LITERAL_PATHSPECS: "1" };

const exclu = (chemin) =>
  EXCLUS.some((e) => chemin === e || chemin.startsWith(`${e}/`)) ||
  MOTIFS_EXCLUS.some((m) => m.test(chemin));

try {
  git(["read-tree", depuis], env);
  const tous = git(["ls-files", "-z"], env).split("\0").filter(Boolean);
  const retires = tous.filter(exclu);
  if (retires.length) {
    const liste = join(git(["rev-parse", "--git-dir"]), "publique.retires");
    writeFileSync(liste, retires.join("\0"));
    git(["rm", "--cached", "-q", "--pathspec-from-file", liste, "--pathspec-file-nul"], env);
    rmSync(liste);
  }
  const restants = git(["ls-files", "-z"], env).split("\0").filter(Boolean);
  const fautifs = restants.filter((c) => exclu(c) || INTERDITS.some((m) => m.test(c)));
  if (fautifs.length) throw new Error(`refusé, ces chemins sortiraient : ${fautifs.join(", ")}`);

  const arbre = git(["write-tree"], env);
  let parent = "";
  try {
    parent = git(["rev-parse", "--verify", "-q", "refs/heads/publique"]);
  } catch {
    parent = "";
  }

  if (parent && git(["rev-parse", `${parent}^{tree}`]) === arbre) {
    console.log(`rien de neuf : publique (${parent.slice(0, 7)}) a déjà cet arbre`);
  } else {
    const version = JSON.parse(readFileSync(join(racine, "package.json"), "utf8")).version;
    const message = `Solo ${version}\n\nPublication du ${new Date().toISOString().slice(0, 10)}.`;
    const commit = git(["commit-tree", arbre, ...(parent ? ["-p", parent] : []), "-m", message]);
    git(["update-ref", "refs/heads/publique", commit, ...(parent ? [parent] : [])]);
    console.log(
      `publique → ${commit.slice(0, 7)} (${restants.length} fichiers publiés, ${retires.length} retenus dans le dépôt privé)`,
    );
  }

  if (pousser) {
    const refs = ["publique:refs/heads/main"];
    if (etiquette) refs.push(`publique:refs/tags/${etiquette}`);
    execFileSync("git", ["push", "public", ...refs], { stdio: "inherit" });
  }
} finally {
  if (existsSync(index)) rmSync(index);
}

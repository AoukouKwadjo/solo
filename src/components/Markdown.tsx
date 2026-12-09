import ReactMarkdown, { type Components } from "react-markdown";
import type { ReactElement } from "react";
import remarkGfm from "remark-gfm";
import { Mention } from "../features/mentions/Mention";
import { PREFIXE_LIEN } from "../features/mentions/mentions";
import { remarqueMentions } from "../features/mentions/remarque";
import {
  AlertTriangle,
  Check,
  ChevronRight,
  Info,
  X,
  type LucideIcon,
} from "lucide-react";

// Styles via classes utilitaires Tailwind (couche `utilities`) appliquées
// directement aux balises → priorité sur le preflight v4 qui remet
// `list-style: none`. (`node` est retiré pour ne pas l'envoyer au DOM.)
const composants: Components = {
  p: ({ node: _n, ...p }) => <p className="my-1 first:mt-0 last:mb-0" {...p} />,
  ul: ({ node: _n, ...p }) => (
    <ul className="my-1 list-disc space-y-0.5 pl-5 marker:text-muted" {...p} />
  ),
  ol: ({ node: _n, ...p }) => (
    <ol className="my-1 list-decimal space-y-0.5 pl-5 marker:text-muted" {...p} />
  ),
  li: ({ node: _n, ...p }) => <li className="pl-0.5" {...p} />,
  strong: ({ node: _n, ...p }) => <strong className="font-semibold text-fg" {...p} />,
  em: ({ node: _n, ...p }) => <em className="italic" {...p} />,
  a: ({ node: _n, href, children, ...p }) =>
    // `[[code]]`, réécrit par `remarqueMentions` : un lien vers l'écran de
    // l'élément, pas vers le web.
    href?.startsWith(PREFIXE_LIEN) ? (
      <Mention code={decodeURIComponent(href.slice(PREFIXE_LIEN.length))}>{children}</Mention>
    ) : (
      <a className="text-indigo-500 underline" target="_blank" rel="noreferrer" href={href} {...p}>
        {children}
      </a>
    ),
  // Inline = pas de langue et pas de saut de ligne ; sinon bloc (géré par <pre>).
  code: ({ node: _n, className, children, ...p }) => {
    const bloc = Boolean(className) || String(children).includes("\n");
    return bloc ? (
      <code className={className} {...p}>
        {children}
      </code>
    ) : (
      <code className="rounded bg-fg/10 px-1 text-[0.85em]" {...p}>
        {children}
      </code>
    );
  },
  pre: ({ node: _n, ...p }) => (
    <pre
      className="my-1 max-h-72 overflow-auto bg-fg/5 p-2 text-[11px] leading-snug whitespace-pre"
      {...p}
    />
  ),
  h1: ({ node: _n, ...p }) => <h1 className="mt-2 text-lg font-bold text-fg" {...p} />,
  h2: ({ node: _n, ...p }) => <h2 className="mt-2 text-base font-semibold text-fg" {...p} />,
  h3: ({ node: _n, ...p }) => <h3 className="mt-2 text-sm font-semibold text-fg" {...p} />,
  blockquote: ({ node: _n, ...p }) => (
    <blockquote className="border-l-2 border-bord pl-3 text-muted italic" {...p} />
  ),
  // Un tableau large défile dans sa propre bande au lieu d'élargir la section
  // qui le contient (au téléphone, il débordait de l'écran).
  table: ({ node: _n, ...p }) => (
    <div className="my-1 max-w-full overflow-x-auto overscroll-x-contain">
      <table className="w-full border-collapse text-sm" {...p} />
    </div>
  ),
  th: ({ node: _n, ...p }) => (
    <th className="border border-bord bg-surface2 px-2 py-1 text-left font-semibold" {...p} />
  ),
  td: ({ node: _n, ...p }) => <td className="border border-bord px-2 py-1" {...p} />,
  // Texte de remplacement pour les icônes inline (`text` est le seul nœud
  // markdown à porter du texte brut) : remplace `:icone:` par le composant
  // Lucide correspondant. Les GFM natifs (tables, listes, gras) ne sont pas
  // touchés — seuls les segments de texte passent ici.
  text: ({ node: _n, children }) => <>{remplacerIcones(String(children))}</>,
};

/** Vocabulaire fermé d'icônes utilisables en markdown, comme les vocabulaires
 *  fermés du cœur (verbes, formats…) : un nom qui n'y figure pas est laissé
 *  tel quel plutôt que de planter le rendu — le markdown vient de sources
 *  variées (cœur, texte saisi), il ne doit jamais faire échouer l'affichage. */
const ICONES: Record<string, LucideIcon> = {
  info: Info,
  alerte: AlertTriangle,
  ok: Check,
  fermer: X,
  fleche: ChevronRight,
};

const MOTIF_ICONE = /:([a-z-]+):/g;

function remplacerIcones(texte: string): (string | ReactElement)[] {
  const morceaux: (string | ReactElement)[] = [];
  let dernier = 0;
  let cle = 0;
  for (const m of texte.matchAll(MOTIF_ICONE)) {
    const Icone = ICONES[m[1]];
    if (!Icone) continue;
    morceaux.push(texte.slice(dernier, m.index));
    morceaux.push(
      <Icone key={`icone-${cle++}`} className="mx-0.5 inline h-[1em] w-[1em] align-[-0.15em]" />,
    );
    dernier = (m.index ?? 0) + m[0].length;
  }
  morceaux.push(texte.slice(dernier));
  return morceaux;
}

/** GFM, puis les mentions `[[code]]` (`features/mentions/`). */
const PLUGINS = [remarkGfm, remarqueMentions];

/** Rend du markdown (GFM : tables, listes…) avec une mise en forme garantie via
 *  classes Tailwind (puces, énumérations, gras, code, liens, tables). */
export function Markdown({ children }: { children: string }) {
  return (
    <div className="markdown text-fg">
      <ReactMarkdown remarkPlugins={PLUGINS} components={composants}>
        {children}
      </ReactMarkdown>
    </div>
  );
}

import * as PopoverPrimitive from "@radix-ui/react-popover";
import * as TooltipPrimitive from "@radix-ui/react-tooltip";
import * as MenuPrimitive from "@radix-ui/react-dropdown-menu";
import * as ScrollPrimitive from "@radix-ui/react-scroll-area";
import type { ComponentProps, ReactNode } from "react";
import { cn } from "../../lib/cn";

// Popover, infobulle, menu et zone défilante. Regroupés dans un seul fichier
// parce qu'ils partagent la même enveloppe visuelle et le même rôle dans
// l'idéation : ouvrir un contenu **sans quitter la page**, donc sans consommer
// un degré de séparation (intra-distance-bornee).

const SURFACE =
  "z-50 border border-bord bg-surface shadow-xl focus:outline-none";

/* ── Popover : le cran « mention » s'ouvre ici ───────────────────────────── */

export const Popover = PopoverPrimitive.Root;
export const PopoverTrigger = PopoverPrimitive.Trigger;
export const PopoverClose = PopoverPrimitive.Close;

export function PopoverContent({
  className,
  align = "start",
  sideOffset = 6,
  ...reste
}: ComponentProps<typeof PopoverPrimitive.Content>) {
  return (
    <PopoverPrimitive.Portal>
      <PopoverPrimitive.Content
        align={align}
        sideOffset={sideOffset}
        className={cn(SURFACE, "max-w-sm p-3 text-sm text-fg", className)}
        {...reste}
      />
    </PopoverPrimitive.Portal>
  );
}

/* ── Infobulle : le « parce que » d'une vue, à coût d'attention nul ──────── */

export const TooltipProvider = TooltipPrimitive.Provider;

export function Tooltip({
  contenu,
  children,
  cote = "top",
}: {
  contenu: ReactNode;
  children: ReactNode;
  cote?: "top" | "right" | "bottom" | "left";
}) {
  if (!contenu) return <>{children}</>;
  return (
    <TooltipPrimitive.Root>
      <TooltipPrimitive.Trigger asChild>{children}</TooltipPrimitive.Trigger>
      <TooltipPrimitive.Portal>
        <TooltipPrimitive.Content
          side={cote}
          sideOffset={5}
          className={cn(SURFACE, "max-w-xs px-2 py-1 text-xs text-fg")}
        >
          {contenu}
        </TooltipPrimitive.Content>
      </TooltipPrimitive.Portal>
    </TooltipPrimitive.Root>
  );
}

/** Bulle NUE — la mécanique de `Tooltip` (survol **et** focus clavier, Radix),
 *  sans l'enveloppe : le contenu apporte sa propre forme. Sert quand ce qui
 *  apparaît est un élément d'interface déjà dessiné (la tuile d'un module), pas
 *  un texte à encadrer.
 *
 *  Son délai est le sien, `0` par défaut : une navigation qui fait attendre 3 s
 *  (le délai de `TooltipProvider`, pensé pour les explications) ne se lit pas. */
export function Bulle({
  contenu,
  children,
  cote = "left",
  delai = 0,
}: {
  contenu: ReactNode;
  children: ReactNode;
  cote?: "top" | "right" | "bottom" | "left";
  delai?: number;
}) {
  return (
    <TooltipPrimitive.Root delayDuration={delai}>
      <TooltipPrimitive.Trigger asChild>{children}</TooltipPrimitive.Trigger>
      <TooltipPrimitive.Portal>
        <TooltipPrimitive.Content side={cote} sideOffset={8} className="z-50">
          {contenu}
        </TooltipPrimitive.Content>
      </TooltipPrimitive.Portal>
    </TooltipPrimitive.Root>
  );
}

/** Infobulle RICHE — même mécanique que `Tooltip`, mais un panneau large et
 *  structuré (comme la mini-fiche au survol d'une tuile de projet) au lieu
 *  d'une simple ligne de texte. Un seul composant générique pour tout élément
 *  actionnable de la plateforme, pas une réimplémentation par écran.
 *
 *  Le délai vient de `TooltipProvider` monté à la racine de l'app
 *  (`App.tsx`, `delayDuration={3000}`) : 3 s d'immobilité avant apparition. */
export function TooltipRiche({
  contenu,
  children,
  cote = "top",
}: {
  contenu: ReactNode;
  children: ReactNode;
  cote?: "top" | "right" | "bottom" | "left";
}) {
  if (!contenu) return <>{children}</>;
  return (
    <TooltipPrimitive.Root>
      <TooltipPrimitive.Trigger asChild>{children}</TooltipPrimitive.Trigger>
      <TooltipPrimitive.Portal>
        <TooltipPrimitive.Content
          side={cote}
          sideOffset={8}
          className={cn(SURFACE, "w-64 p-3 text-left text-xs text-fg")}
        >
          {contenu}
        </TooltipPrimitive.Content>
      </TooltipPrimitive.Portal>
    </TooltipPrimitive.Root>
  );
}

/* ── Menu déroulant ──────────────────────────────────────────────────────── */

export const Menu = MenuPrimitive.Root;
export const MenuTrigger = MenuPrimitive.Trigger;

export function MenuContent({
  className,
  align = "end",
  sideOffset = 4,
  ...reste
}: ComponentProps<typeof MenuPrimitive.Content>) {
  return (
    <MenuPrimitive.Portal>
      <MenuPrimitive.Content
        align={align}
        sideOffset={sideOffset}
        className={cn(SURFACE, "min-w-44 py-1", className)}
        {...reste}
      />
    </MenuPrimitive.Portal>
  );
}

export function MenuItem({
  className,
  ...reste
}: ComponentProps<typeof MenuPrimitive.Item>) {
  return (
    <MenuPrimitive.Item
      className={cn(
        "flex cursor-pointer items-center gap-2 px-3 py-1.5 text-xs text-fg outline-none",
        "data-[highlighted]:bg-fg/10 data-[disabled]:pointer-events-none data-[disabled]:opacity-50",
        className,
      )}
      {...reste}
    />
  );
}

export function MenuSeparator({
  className,
  ...reste
}: ComponentProps<typeof MenuPrimitive.Separator>) {
  return (
    <MenuPrimitive.Separator className={cn("my-1 h-px bg-bord", className)} {...reste} />
  );
}

/* ── Zone défilante : l'endroit du reste (intra-place-du-reste) ──────────── */

export function ScrollArea({
  className,
  children,
  ...reste
}: ComponentProps<typeof ScrollPrimitive.Root>) {
  return (
    <ScrollPrimitive.Root
      className={cn("overflow-hidden", className)}
      scrollHideDelay={400}
      {...reste}
    >
      <ScrollPrimitive.Viewport className="h-full w-full">
        {children}
      </ScrollPrimitive.Viewport>
      <ScrollPrimitive.Scrollbar
        orientation="vertical"
        className="flex w-1.5 touch-none p-px transition-opacity select-none"
      >
        <ScrollPrimitive.Thumb className="flex-1 bg-fg/25" />
      </ScrollPrimitive.Scrollbar>
    </ScrollPrimitive.Root>
  );
}

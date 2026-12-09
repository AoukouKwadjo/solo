import * as Primitive from "@radix-ui/react-tabs";
import type { ComponentProps } from "react";
import { cn } from "../../lib/cn";

// Onglets, sur Radix Tabs. Deux usages distincts, d'où la variante :
//
//   `badge`  — les pages d'un module, sous la barre de titre (intra-trois-niveaux)
//   `souligne` — les groupes de questions d'une demande groupée (S21)
//
// Radix apporte ce qu'un `<div onClick>` n'a pas : rôles `tablist`/`tab`/
// `tabpanel`, flèches gauche/droite, et un seul onglet dans l'ordre de
// tabulation.

export const Tabs = Primitive.Root;

export function TabsList({
  className,
  variante = "badge",
  ...reste
}: ComponentProps<typeof Primitive.List> & { variante?: "badge" | "souligne" }) {
  return (
    <Primitive.List
      className={cn(
        "flex shrink-0 items-center gap-1 overflow-x-auto",
        variante === "souligne" && "border-b border-bord",
        className,
      )}
      {...reste}
    />
  );
}

export function TabsTrigger({
  className,
  variante = "badge",
  ...reste
}: ComponentProps<typeof Primitive.Trigger> & { variante?: "badge" | "souligne" }) {
  return (
    <Primitive.Trigger
      className={cn(
        "inline-flex items-center gap-1.5 whitespace-nowrap text-xs font-medium transition",
        "focus-visible:ring-2 focus-visible:ring-indigo-500 focus-visible:outline-none",
        "disabled:cursor-not-allowed disabled:opacity-50",
        variante === "badge"
          ? "px-2.5 py-1 text-muted hover:bg-fg/5 data-[state=active]:bg-fg/10 data-[state=active]:text-fg"
          : "-mb-px border-b-2 border-transparent px-3 py-2 text-muted hover:text-fg data-[state=active]:border-indigo-500 data-[state=active]:text-fg",
        className,
      )}
      {...reste}
    />
  );
}

export function TabsContent({
  className,
  ...reste
}: ComponentProps<typeof Primitive.Content>) {
  return (
    <Primitive.Content
      className={cn("min-h-0 focus-visible:outline-none", className)}
      {...reste}
    />
  );
}

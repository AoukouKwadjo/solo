import type {
  InputHTMLAttributes,
  LabelHTMLAttributes,
  SelectHTMLAttributes,
  TextareaHTMLAttributes,
} from "react";
import { cn } from "../../lib/cn";

// Remplace TextInput / Textarea / Select / Label de flowbite-react.
//
// `Select` reste un `<select>` natif, comme celui de flowbite : le Select de
// Radix est une liste reconstruite en JavaScript, ce qui coûte du poids et de
// l'attention pour sept usages qui n'en demandent pas. Le natif est aussi le
// seul à rendre correctement une longue liste sans virtualisation.

const CHAMP =
  "w-full border border-bord bg-surface text-fg placeholder:text-muted/70 " +
  "focus:border-indigo-500 focus:ring-1 focus:ring-indigo-500 focus:outline-none " +
  "disabled:cursor-not-allowed disabled:opacity-60";

export interface TextInputProps
  extends Omit<InputHTMLAttributes<HTMLInputElement>, "size"> {
  sizing?: "sm" | "md";
}

export function TextInput({ className, sizing = "md", ...reste }: TextInputProps) {
  return (
    <input
      className={cn(
        CHAMP,
        sizing === "sm" ? "px-2 py-1 text-xs" : "px-3 py-2 text-sm",
        className,
      )}
      {...reste}
    />
  );
}

export function Textarea({
  className,
  rows = 3,
  ...reste
}: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return (
    <textarea rows={rows} className={cn(CHAMP, "px-3 py-2 text-sm", className)} {...reste} />
  );
}

export interface SelectProps
  extends Omit<SelectHTMLAttributes<HTMLSelectElement>, "size"> {
  sizing?: "sm" | "md";
}

export function Select({ className, sizing = "md", ...reste }: SelectProps) {
  return (
    <select
      className={cn(
        CHAMP,
        "appearance-none pr-7",
        sizing === "sm" ? "px-2 py-1 text-xs" : "px-3 py-2 text-sm",
        className,
      )}
      {...reste}
    />
  );
}

export function Label({
  className,
  ...reste
}: LabelHTMLAttributes<HTMLLabelElement>) {
  return <label className={cn("block text-sm font-medium text-fg", className)} {...reste} />;
}

// Primitives d'interface du dépôt. Remplacent flowbite-react : le code est ici,
// donc il se modifie au lieu d'être surchargé, et il utilise les tokens du thème
// (`bg-surface`, `text-fg`, `border-bord`) au lieu de les combattre.
//
// Ce qui vient de Radix — dialog, tabs, popover, tooltip, menu, scroll — n'est
// pris que pour l'accessibilité au clavier et le piège de focus. Ce qui n'en a
// pas besoin (bouton, badge, carte, champs) est du Tailwind nu.

export { Button, type ButtonProps } from "./button";
export { Badge, type BadgeProps } from "./badge";
export { Card, type CardProps } from "./card";
export { DetailPanel, type DetailPanelProps } from "./detail-panel";
export {
  TextInput,
  type TextInputProps,
  Textarea,
  Select,
  type SelectProps,
  Label,
} from "./champs";
export {
  Dialog,
  DialogTrigger,
  DialogClose,
  DialogContent,
  type DialogContentProps,
  DialogBody,
  DialogFooter,
} from "./dialog";
export { Tabs, TabsList, TabsTrigger, TabsContent } from "./tabs";
export {
  Popover,
  PopoverTrigger,
  PopoverClose,
  PopoverContent,
  TooltipProvider,
  Tooltip,
  TooltipRiche,
  Bulle,
  Menu,
  MenuTrigger,
  MenuContent,
  MenuItem,
  MenuSeparator,
  ScrollArea,
} from "./surcouches";

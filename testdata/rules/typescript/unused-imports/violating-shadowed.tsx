import type { Widget } from "./widget";
import type { Gadget } from "./gadget";

function Widget() { return null; }
export function mount() {
  const Gadget = 1;
  return Widget() ?? Gadget;
}

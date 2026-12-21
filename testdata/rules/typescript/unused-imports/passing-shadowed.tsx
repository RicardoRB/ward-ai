import type { Preview } from "./types";
import type { Item } from "./item";
import type { Row } from "./row";
import type { Mode } from "./mode";
import type { Shape } from "./shape";
import { useState } from "react";

function Preview() { return null; }
export function Panel(props: { items: number[] }) {
  const [current] = useState<Preview | null>(null);
  return current ? Preview() : null;
}

export function Details(props: { items: number[] }) {
  const Item = props.items[0];
  const [chosen] = useState<Item | null>(null);
  return chosen ?? Item;
}

export function Table() {
  for (const Row of [1, 2]) {
    const value = [] as Row[];
    return value.length + Row;
  }
  return 0;
}

export function Annotated(Mode: number) {
  let chosen: Mode | undefined;
  return chosen ?? Mode;
}

export function Checked(Shape: number) {
  const value = { sides: 3 } satisfies Shape;
  return value ?? Shape;
}

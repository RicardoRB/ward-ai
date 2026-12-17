import { For } from "solid-js";

const list = (items: string[]) => (
  <ul>
    <For each={items}>{(item) => <li>{item}</li>}</For>
  </ul>
);
const names = ["a"].map((n) => n);
// const x = <ul>{items.map((item) => <li />)}</ul>;
const text = "<ul>{items.map((item) => <li />)}</ul>";

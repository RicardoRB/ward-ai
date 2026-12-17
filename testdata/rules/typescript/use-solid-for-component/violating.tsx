import { createSignal } from "solid-js";

const list = (items: string[]) => <ul>{items.map((item) => <li>{item}</li>)}</ul>;

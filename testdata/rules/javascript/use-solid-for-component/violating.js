import { createSignal } from "solid-js";

const list = (items) => <ul>{items.map((item) => <li>{item}</li>)}</ul>;

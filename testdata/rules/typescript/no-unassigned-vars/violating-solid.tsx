import { onMount } from "solid-js";
let value: string | undefined;
let holder: { node: HTMLInputElement } | undefined;
let seen: HTMLInputElement | undefined;
let either: HTMLInputElement | undefined;
export const view = () => (
  <div>
    <input value={value} />
    <input ref={holder.node} />
    <input ref={(element) => onMount(() => element.after(seen!))} />
    <input ref={either || undefined} />
  </div>
);

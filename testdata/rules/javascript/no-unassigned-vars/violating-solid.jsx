import { onMount } from "solid-js";
let value;
let holder;
let seen;
let either;
export const view = () => (
  <div>
    <input value={value} />
    <input ref={holder.node} />
    <input ref={(element) => onMount(() => element.after(seen))} />
    <input ref={either || undefined} />
  </div>
);

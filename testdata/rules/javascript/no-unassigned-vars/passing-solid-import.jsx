import { onMount } from "solid-js";
let input;
let bang;
let parens;
let panel;
onMount(() => input?.focus());
export const view = () => (
  <div>
    <input ref={input} />
    <input ref={(bang)} />
    <input ref={(parens)} />
    <Panel ref={panel} />
  </div>
);
console.log(bang, parens, panel);

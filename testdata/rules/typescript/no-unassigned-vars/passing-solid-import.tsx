import { onMount } from "solid-js";
let input: HTMLInputElement | undefined;
let bang: HTMLInputElement | undefined;
let parens: HTMLInputElement | undefined;
let panel: HTMLElement | undefined;
let cast: HTMLInputElement | undefined;
let checked: HTMLInputElement | undefined;
let chained: HTMLInputElement | undefined;
onMount(() => input?.focus());
export const view = () => (
  <div>
    <input ref={input} />
    <input ref={bang!} />
    <input ref={(parens)} />
    <input ref={cast as HTMLInputElement} />
    <input ref={checked satisfies HTMLInputElement | undefined} />
    <input ref={(chained as unknown) as HTMLInputElement} />
    <Panel ref={panel} />
  </div>
);
console.log(bang, parens, panel, cast, checked, chained);

import { $, component$, useTask$ } from '@builder.io/qwik';

const top = () => 1;

export const Panel = component$(() => {
  const print = $((message: string) => console.log(message));
  const local = 5;
  const plain = () => 2;

  useTask$(() => {
    print('x');
    top();
    console.log(local);
  });

  console.log(plain());

  return (
    <div>
      <button onClick$={print}>go</button>
      <button onClick$={() => 1}>again</button>
      <button onClick={plain}>native</button>
    </div>
  );
});

import { component$, useTask$ } from '@builder.io/qwik';

export const Panel = component$(() => {
  const print = (message: string) => console.log(message);
  const click = () => 1;

  useTask$(() => {
    print('hello');
  });

  return <button onClick$={click}>go</button>;
});

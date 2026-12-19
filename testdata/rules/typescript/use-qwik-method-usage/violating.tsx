import { component$, useSignal, useTask$ } from '@builder.io/qwik';

export const Counter = () => {
  const count = useSignal(0);
  return count;
};

export function helper() {
  useTask$(() => {});
}

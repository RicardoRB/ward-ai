import { createSignal } from 'solid-js';

export function Greeting(props: { name: string; title: string }) {
  return `${props.title} ${props.name}`;
}

export const Badge = (props: { label: string }) => props.label;

function helper({ a, b }: { a: number; b: number }) {
  return a + b;
}

export const total = helper({ a: 1, b: 2 });
export const [count] = createSignal(0);
// function Comment({ name }) {}
export const text = 'function Text({ name }) {}';

import { createSignal } from 'solid-js';

export function Greeting(props) {
  return `${props.title} ${props.name}`;
}

export const Badge = (props) => props.label;

function helper({ a, b }) {
  return a + b;
}

export const total = helper({ a: 1, b: 2 });
export const [count] = createSignal(0);
// function Comment({ name }) {}
export const text = 'function Text({ name }) {}';

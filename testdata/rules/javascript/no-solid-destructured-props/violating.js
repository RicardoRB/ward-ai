import { createSignal } from 'solid-js';

export function Greeting({ name, title }) {
  return `${title} ${name}`;
}

export const Badge = ({ label }) => label;

export const [count] = createSignal(0);

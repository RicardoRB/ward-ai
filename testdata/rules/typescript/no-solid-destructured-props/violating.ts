import { createSignal } from 'solid-js';

export function Greeting({ name, title }: { name: string; title: string }) {
  return `${title} ${name}`;
}

export const Badge = ({ label }: { label: string }) => label;

export const [count] = createSignal(0);

import { useState } from 'react';

export function Greeting({ name, title }) {
  const [count] = useState(0);
  return `${title} ${name} ${count}`;
}

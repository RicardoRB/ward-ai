import { useState, useEffect } from 'react';

export function Panel(open: boolean) {
  if (open) {
    const [count] = useState(0);
  }
  for (let i = 0; i < 2; i++) {
    useEffect(() => {});
  }
  if (!open) {
    return null;
  } else {
    useState(1);
  }
  while (open) useEffect(() => {});
  return null;
}

import { useState, useEffect } from 'react';

export function Panel(open: boolean) {
  const [count] = useState(0);
  useEffect(() => {
    if (open) {
      console.log(count);
    }
  });
  if (open) {
    return null;
  }
  return count;
}
const note = "if (open) { useState(0); }";
// if (open) { useState(0); }
const text = `if (open) { useState(0); }`; // ward #1032

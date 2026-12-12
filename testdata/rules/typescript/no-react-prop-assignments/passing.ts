import React from 'react';

export function Counter(props: any) {
  const local = { ...props };
  local.count = 0;
  let count = props.count;
  count++;
  const note = 'props.count = 0';
  // props.count = 0;
  const text = `props.count = 0`; // ward #1032
  return count;
}

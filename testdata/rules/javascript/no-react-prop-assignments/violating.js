import React from 'react';

export function Counter(props) {
  props.count = 0;
  props.total += 1;
  props.hits++;
  --props.misses;
  return props.count;
}

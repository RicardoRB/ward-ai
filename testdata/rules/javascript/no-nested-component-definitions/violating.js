import React from 'react';

export function Page() {
  function Row() {
    return <li>row</li>;
  }
  const Cell = () => <td>cell</td>;
  return <ul><Row /><Cell /></ul>;
}

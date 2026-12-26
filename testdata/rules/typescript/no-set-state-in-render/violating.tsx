import React, { memo, useState } from 'react';

export function Counter({ open }: { open: boolean }) {
  const [count, setCount] = useState(0);
  const [label, setLabel] = useState('');
  if (open) setCount(count + 1);
  if (open) {
    setLabel('open');
  }
  open && setLabel('again');
  setCount(1);
  return <div>{label}</div>;
}

const Arrow = () => {
  const [value, setValue] = useState(0);
  setValue(2);
  return <b>{value}</b>;
};

export const Wrapped = memo(() => {
  const [value, setValue] = React.useState<number>(0);
  setValue(3);
  return <i>{value}</i>;
});

function NullOnly({ done }: { done: boolean }): null {
  const [, setItems] = useState([]);
  if (!done) {
    setItems([]);
  }
  return null;
}

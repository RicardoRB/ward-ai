import { useCallback, useEffect, useMemo, useState } from 'react';

export function Counter({ open, value }: { open: boolean; value: number }) {
  const [count, setCount] = useState(0);
  const [previous, setPrevious] = useState(value);
  const [label, setLabel] = useState('');
  useEffect(() => {
    if (open) setCount((c) => c + 1);
  }, [open]);
  const onClick = () => setCount(count + 1);
  function onReset() {
    setLabel('');
  }
  const bump = useCallback(() => {
    setCount(1);
  }, []);
  const memo = useMemo(() => {
    setLabel('memo');
    return 1;
  }, []);
  if (previous !== value) {
    setPrevious(value);
  }
  const items = [1, 2].map((n) => {
    setCount(n);
    return n;
  });
  return (
    <div onClick={onClick} onBlur={() => setLabel('blur')}>
      {memo}
      {items}
      <button onClick={onReset}>{label}</button>
      <button onClick={bump}>bump</button>
    </div>
  );
}

function helper(setCount: (n: number) => void) {
  setCount(1);
}

export function Shadow() {
  const [count, setCount] = useState(0);
  const run = (setCount: (n: number) => void) => {
    setCount(1);
  };
  // setCount(2);
  const text = 'setCount(3)';
  return <p onClick={() => run(setCount)}>{count}{text}</p>;
}

export function Outside() {
  const props = { setCount: (n: number) => n };
  props.setCount(1);
  return <p />;
}

function Helper() {
  const [, setItems] = useState([]);
  setItems([]);
  return 1;
}

function SilentHelper(list) {
  list.setItems([]);
  return null;
}

function plain() {
  const [, setItems] = useState([]);
  setItems([]);
  return null;
}

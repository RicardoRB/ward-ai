import { useCallback, useEffect, useMemo, useState } from 'react';

export function Counter(props) {
  const [count, setCount] = useState(0);
  const label = props.id;

  useEffect(() => {
    document.title = label + count;
  }, [label]);

  const add = useCallback(() => setCount(count + 1), [count, setCount]);
  const quiet = useMemo(() => 1, [label]);
  const loose = useEffect(() => {
    run(count);
  }, label);

  return [add, quiet, loose];
}

export function Unstable(props) {
  const box = useRef(null);
  const [rows, setRows] = useState([]);
  const [count, setCount] = useState(0);
  const add = useCallback(() => setCount(count + 1), [count]);
  useEffect(() => {
    box.current?.focus();
    setRows([]);
    add();
  }, []);
  return rows;
}

export function Derived(props) {
  const first = props.first;
  const second = props.second;
  const unrelated = props.other;
  const key = first + second;
  useEffect(() => {
    run(first, second);
  }, [key]);
  useEffect(() => {
    run(first);
  }, [first, unrelated]);
}

export function ListedInputs(props) {
  const box = useRef(null);
  const focus = useCallback(() => box.current?.focus(), [box]);
  useEffect(() => {
    focus();
    run(props.id);
  }, [props.id]);
}

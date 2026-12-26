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

export function Unstable(props: { first: string; second: string; other: string }) {
  const box = useRef<HTMLDivElement>(null);
  const [rows, setRows] = useState<string[]>([]);
  const [count, setCount] = useState<number>(0);
  const add = useCallback(() => setCount(count + 1), [count]);
  useEffect(() => {
    box.current?.focus();
    setRows([]);
    add();
  }, []);
  return rows;
}

export function Derived(props: { first: string; second: string; other: string }) {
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

export function ListedInputs(props: { id: string }) {
  const box = useRef<HTMLDivElement>(null);
  const focus = useCallback(() => box.current?.focus(), [box]);
  useEffect(() => {
    focus();
    run(props.id);
  }, [props.id]);
}

export function UnreadCallback(props: { id: string }) {
  const clear = useCallback(() => run(), []);
  useEffect(() => {
    run(props.id);
  }, [props.id, clear]);
}

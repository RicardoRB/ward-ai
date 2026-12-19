import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useEffect as other } from './my-hooks';

const limit = 10;

export function Counter(props) {
  const [count, setCount] = useState(0);
  const ref = useRef(null);
  const ratio = 2;
  const label = props.id;

  useEffect(() => {
    document.title = label + count + limit + ratio;
    ref.current = count;
  }, [label, count]);

  const add = useCallback(() => setCount(count + 1), [count]);
  const view = useMemo(() => props.items.length, [props.items]);
  const covered = useMemo(() => props.id, [props]);
  useEffect(() => {
    run();
  });
  other(() => label, []);

  useEffect(() => {
    const local = label + 1;
    run(local);
  }, [label]);

  return [add, view, covered];
}

export function Generic() {
  const [open, setOpen] = useState<boolean | null>(null);
  const [rows, setRows] = useState<string[]>([]);
  useEffect(() => {
    setOpen(true);
    setRows([]);
  }, []);
  return [open, rows];
}

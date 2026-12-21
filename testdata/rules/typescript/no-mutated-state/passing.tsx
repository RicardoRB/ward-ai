import { useRef, useState } from 'react';

export function List() {
  const [picked, setPicked] = useState<number[]>([]);
  const [other, setOther] = useState<number[]>([]);
  const [form, setForm] = useState({ name: '', tags: [] });
  const log = useRef<number[]>([]);
  const add = (x: number) => {
    setPicked([...picked, x]);
  };
  const copy = (x: number) => {
    const next = [...picked];
    next.push(x);
    setPicked(next);
  };
  const order = () => {
    setPicked(picked.toSorted());
    setPicked([...picked].sort());
    setPicked(picked.slice().reverse());
  };
  const functional = (x: number) => {
    setPicked((previous) => [...previous, x]);
  };
  const rename = (name: string) => {
    setForm({ ...form, name });
    setForm((previous) => ({ ...previous, tags: previous.tags.concat(name) }));
  };
  const unrelated = (x: number) => {
    other.push(x);
    log.current.push(x);
    setPicked([x]);
  };
  const local = () => {
    const values = [];
    values.push(1);
    setPicked(values);
  };
  const shadow = (picked: number[]) => {
    picked.push(1);
    setOther(other);
  };
  // picked.push(1); setPicked(picked);
  const text = 'picked.push(1); setPicked(picked)';
  return <div>{add}{copy}{order}{functional}{rename}{unrelated}{local}{shadow}{text}</div>;
}

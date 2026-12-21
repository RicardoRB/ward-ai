import { useRef, useState } from 'react';

export function List() {
  const [picked, setPicked] = useState([]);
  const [other, setOther] = useState([]);
  const [form, setForm] = useState({ name: '', tags: [] });
  const log = useRef([]);
  const add = (x) => {
    setPicked([...picked, x]);
  };
  const copy = (x) => {
    const next = [...picked];
    next.push(x);
    setPicked(next);
  };
  const order = () => {
    setPicked(picked.toSorted());
    setPicked([...picked].sort());
    setPicked(picked.slice().reverse());
  };
  const functional = (x) => {
    setPicked((previous) => [...previous, x]);
  };
  const rename = (name) => {
    setForm({ ...form, name });
    setForm((previous) => ({ ...previous, tags: previous.tags.concat(name) }));
  };
  const unrelated = (x) => {
    other.push(x);
    log.current.push(x);
    setPicked([x]);
  };
  const local = () => {
    const values = [];
    values.push(1);
    setPicked(values);
  };
  const shadow = (picked) => {
    picked.push(1);
    setOther(other);
  };
  // picked.push(1); setPicked(picked);
  const text = 'picked.push(1); setPicked(picked)';
  return <div>{add}{copy}{order}{functional}{rename}{unrelated}{local}{shadow}{text}</div>;
}

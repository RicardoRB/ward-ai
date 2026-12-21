import { useState } from 'react';

export function List() {
  const [picked, setPicked] = useState<number[]>([]);
  const [form, setForm] = useState({ name: '', tags: [] });
  const add = (x: number) => {
    picked.push(x);
    setPicked(picked);
  };
  const order = () => {
    picked.sort();
    setPicked(picked);
  };
  const rename = (name: string) => {
    form.name = name;
    setForm(form);
  };
  const tag = (value: string) => {
    form.tags.push(value);
    setForm(form);
  };
  const flip = () => setPicked(picked.reverse());
  const drop = () => {
    picked.pop();
    picked.shift();
    setPicked(picked);
  };
  return <div onClick={() => { picked.splice(0, 1); setPicked(picked); }}>{add}{order}{rename}{tag}{flip}{drop}</div>;
}

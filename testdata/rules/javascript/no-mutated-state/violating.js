import { useState } from 'react';

export function List() {
  const [picked, setPicked] = useState([]);
  const [form, setForm] = useState({ name: '', tags: [] });
  const add = (x) => {
    picked.push(x);
    setPicked(picked);
  };
  const order = () => {
    picked.sort();
    setPicked(picked);
  };
  const rename = (name) => {
    form.name = name;
    setForm(form);
  };
  const tag = (value) => {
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

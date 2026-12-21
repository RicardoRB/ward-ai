import { useMemo } from 'react';

export function Rows({ items, id }: { items: { id: string }[]; id: string }) {
  const stable = useMemo(() => crypto.randomUUID(), []);
  const seed = useMemo(() => Math.random(), []);
  return (
    <ul style={{ opacity: Math.random() }} data-stamp={Date.now()}>
      {items.map((item) => <Row key={item.id} {...item} />)}
      {items.map((item) => <Row key={`row-${item.id}`} {...item} />)}
      {items.map((item) => <Row key={stable + item.id} {...item} />)}
      <Row key={id} opacity={Math.random()} />
      <Row key={String(seed)} name={'key={Math.random()}'} />
      <Row key={useMemo(() => Date.now(), [])} />
      <Row key={Math.random} />
    </ul>
  );
}

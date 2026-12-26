export function Rows({ items }: { items: { id: string }[] }) {
  return (
    <ul>
      {items.map((item) => <Row key={Math.random()} {...item} />)}
      {items.map((item) => <Row key={`row-${Date.now()}`} {...item} />)}
      {items.map((item) => <Row key={'row-' + Math.random()} {...item} />)}
      {items.map((item) => <Row key={String(Math.random())} {...item} />)}
      {items.map((item) => <Row key={crypto.randomUUID()} {...item} />)}
      {items.map((item, index) => <Row key={index + Date.now()} {...item} />)}
      {items.map((item) => <Row key={window.crypto.randomUUID()} {...item} />)}
    </ul>
  );
}

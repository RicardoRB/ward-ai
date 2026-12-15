export function view(list: number[]) {
  const Total = list.length;
  const Other = wrap(list);
  return <Other value={list.length} />;
}
export function typed() {
  const Row = build();
  const rows: Array<Row> = [];
  return rows;
}
export function elsewhere() {
  const App = build();
  return App;
}
export function renders() {
  const App = () => null;
  return <App />;
}

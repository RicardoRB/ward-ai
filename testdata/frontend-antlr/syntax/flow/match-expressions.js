// @flow
const label = match (status) {
  'ok' => 1,
  'late' | 'gone' => 2,
  {kind: 'user', id: const id} if (id > 0) => lookup(id),
  [first, ...rest] => first,
  _ => 0,
};
const nested = match (a.b) { 1 => match (c) { 2 => 3, _ => 4 }, _ => 5 };
function pick(x: number): string {
  return match (x) { 0 => 'zero', _ => 'many' };
}

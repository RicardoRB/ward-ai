// @flow
function f(o) {
  o.total = o.total + 1;
}
function narrow(input: Wide): Narrow {
  let value: Wide | Narrow = input;
  value = value as Narrow;
  value = (value: any);
  return value;
}
function members(o: Wide, count: number) {
  o.kind = o.kind as string;
  count = count as number;
  return [count as number, o as Narrow];
}
// o.total = o.total;
const quoted1032 = "o.total = o.total;";
const templated1032 = `o.total = o.total;`; // ward #1032

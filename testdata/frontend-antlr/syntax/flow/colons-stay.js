// @flow
const ternary = a ? b : c;
const nested = a ? (b ? c : d) : e;
const object = { key: a ? 1 : 2, other: (x) => x };
outer: for (const item of list) {
  if (item) continue outer;
}
switch (kind) {
  case 'a':
    break;
  default:
    break;
}
const fn = (x) => (x ? 1 : 2);
const lookup = cond ? (value) : other;
const optional = obj?.a?.[0];
const nullish = a ?? b;

const a = x ?? 1;
const b = x && y;
const c = x === null;
const d = x ?? 2;
const f = `${a}${b}` || '0';
const g = `${a}` && y;
const h = `${a}` === b;
const i = (`${a}${b}`) || 'none';
const j = a + `${b}` || 'z';

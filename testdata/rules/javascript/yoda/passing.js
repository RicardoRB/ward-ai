const x = 5;
if (x === 3) {
  console.info('a');
}
if (1 === 2) {
  console.info('b');
}
if (x < 0) {
  console.info('c');
}
const y = 3 + x;
export function same(prefixNum, prefix) {
  return `${prefixNum}` !== prefix;
}

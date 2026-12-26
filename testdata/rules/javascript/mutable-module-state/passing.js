let total = 0;
total += 1;

export const items = [];

export function add(value) {
  items.push(value);
}

export function local() {
  let count = 0;
  count += 1;
  return count;
}

export function shadow(total) {
  total = total + 1;
  return total;
}

export const read = () => total;

var legacy = 0;

export function bump() {
  legacy += 1;
}

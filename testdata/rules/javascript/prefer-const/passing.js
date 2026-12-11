export function total(values) {
  let count = values.length;
  count += 1;
  let late;
  if (values.length) {
    late = 1;
  }
  return count + (late || 0);
}
export function sum(items) {
  let total = 0;
  for (let i = 0, len = items.length; i < len; i++) {
    total += items[i];
  }
  let file = [];
  file = file.concat(items.map(String));
  return total + file.length;
}

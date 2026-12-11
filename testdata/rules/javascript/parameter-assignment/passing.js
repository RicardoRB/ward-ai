function bump(count, step) {
  let total = count;
  total += step;
  const copy = { count };
  copy.count = 1;
  const text = "count = 1";
  const quoted = `count = 1`;
  // count = 1;
  return total;
}
const shadow = (value) => {
  const inner = () => {
    let value = 2;
    value = 3;
    return value;
  };
  return inner() + value;
};

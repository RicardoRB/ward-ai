const total = 10;

export function sum(values) {
  let total = 0;
  for (const value of values) {
    total += value;
  }
  return total;
}

export function label(name) {
  const render = (name) => `<${name}>`;
  return render(name);
}

export function total(values) {
  const count = values.length;
  return count;
}

export async function spreadModule(g) {
  const module = await g();
  return { ...module };
}

export function choose(flag) {
  if (flag) {
    var chosen = flag > 1;
  } else {
    var chosen = true;
  }
  return chosen;
}

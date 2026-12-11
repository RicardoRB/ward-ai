export function total(values) {
  let first = values.length;
  let a = 1;
  let b = 2;
  return first + a + b;
}

export function guarded(values) {
  let first = values.length;
  let a = 1;
  // a comment line is not a statement
  // so these four comment lines
  // add no distance between
  // the declaration and its use
  return first + a;
}

export async function assigned(task) {
  let failure;
  try {
    await task();
  } catch (error) {
    failure = error;
  }
  const a = 1;
  const b = 2;
  const c = 3;
  const d = 4;
  return [failure, a, b, c, d];
}

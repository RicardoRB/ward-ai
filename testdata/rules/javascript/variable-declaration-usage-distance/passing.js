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
export function scan(parts, path) {
  const lastIndex = parts.length - 1;
  for (let j = 0, pos = 0, len = parts.length; j < len; j++) {
    const found = path.indexOf(parts[j], pos);
    if (found === -1) {
      return -1;
    }
    pos = found + parts[j].length;
    if (j === lastIndex) {
      return pos;
    }
  }
  return 0;
}

export function countDown(count, label) {
  if (count <= 0) {
    return 0;
  }
  return countDown(count - 1, label);
}

export function walk(depth, trace) {
  return depth > 0 ? walk(depth - 1, trace) : 0;
}

export function climb(depth, trace) {
  console.log(depth);
  return depth > 0 ? climb(depth - 1, trace) : 0;
}

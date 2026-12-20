export function countDown(count: number, label: string): number {
  if (count <= 0) {
    return 0;
  }
  return countDown(count - 1, label);
}

export function walk(depth: number, trace: string[]): number {
  return depth > 0 ? walk(depth - 1, trace) : 0;
}

export function descend(depth: number, trace: string): number {
  return descend(depth - 1, trace);
}

export function climb(depth: number, trace: string[]): number {
  console.log(depth);
  return depth > 0 ? climb(depth - 1, trace) : 0;
}

export function count(limit: number): number {
  let total = 0;
  while (total < limit) {
    total++;
  }
  return total;
}

export function drain(queue: number[]): void {
  while (queue.length > 0) {
    queue.pop();
  }
}

export function walk(start: number, end: number): void {
  for (let position = start; position < end; position += 2) {
    console.log(position);
  }
}

export function until(next: () => number, goal: number): void {
  let value = next();
  while (value !== goal) {
    value = next();
  }
}

let stopped = false;
export function stop(): void {
  stopped = true;
}
export function run(): void {
  while (!stopped) {
    console.log('running');
  }
}

export function reads(items: string[]): void {
  let found = false;
  const mark = (): void => {
    found = true;
  };
  while (!found) {
    mark();
  }
  // while (found) {} in a comment
  const text = 'while (found) {}';
  console.log(items, text);
}

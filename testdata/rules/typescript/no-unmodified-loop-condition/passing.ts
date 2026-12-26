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

declare function kind(id: string): string;
declare function next(id: string): string;
export function follow(start: string): string {
  let id = start;
  while (kind(id) === 'x') id = next(id);
  return id;
}

export function follow_in_block(start: string): string {
  let id = start;
  while (kind(id) === 'x') {
    id = next(id);
  }
  return id;
}

export function by_param(id: string): string {
  while (kind(id) === "x") id = next(id);
  return id;
}

export const arrow = (id: string): string => {
  while (kind(id) === "x") id = next(id);
  return id;
};

export async function by_await(id: string): Promise<string> {
  while (kind(id) === "x") id = await Promise.resolve(next(id));
  return id;
}

export function chain(id: string, other: { next: (id: string) => string }): string {
  while (kind(id) === "x") id = other.next(id);
  return id;
}

// One operand of an && chain never changes, but the other does, so the loop still ends.
export function settle(mode: string | undefined, id: string): string {
  while (mode === undefined && kind(id) === "x")
    id = next(id);
  return id;
}

export function countDown(enabled: boolean, left: number): number {
  while (enabled && left > 0) {
    left -= 1;
  }
  return left;
}

export function wrapped(enabled: boolean, left: number): number {
  while ((enabled && left > 0)) {
    left -= 1;
  }
  return left;
}
export function* delegate(ready) {
  while (!(yield* ready)) yield 1;
  while (yield ready) {}
  while ((yield* ready) === false) {}
  let go = true;
  while (go && (yield)) {}
  for (; yield go; ) {}
  do {} while (!(yield));
}

let total = 0;
total += 1;

export const items: string[] = [];

export function add(value: string): void {
  items.push(value);
}

export function local(): number {
  let count = 0;
  count += 1;
  return count;
}

export function shadow(total: number): number {
  total = total + 1;
  return total;
}

if (total > 0) {
  total = 2;
}

export const read = (): number => total;

var legacy = 0;

export function bump(): void {
  legacy += 1;
}

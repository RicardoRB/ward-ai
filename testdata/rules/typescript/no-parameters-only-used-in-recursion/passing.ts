export function countDown(count: number, label: string): string {
  if (count <= 0) {
    return label;
  }
  return countDown(count - 1, label);
}

export function sum(values: number[], total: number): number {
  if (values.length === 0) {
    return total;
  }
  return sum(values.slice(1), total + values[0]);
}

export function visit(node: object, visitor: (item: object) => void): void {
  visitor(node);
}

export function pick({ first }: { first: number }, flag: boolean): number {
  return flag ? first : pick({ first }, flag);
}

// function loop(a: number) { return loop(a); }
export const text = 'function loop(a) { return loop(a); }';

export async function render(input: string, depth: number): Promise<string> {
  const { render } = await import('./other');
  return render(input, depth);
}

export function wrap(value: number): number {
  const wrap = (item: number): number => item * 2;
  return wrap(value);
}

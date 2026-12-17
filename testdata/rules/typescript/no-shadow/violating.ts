const total = 10;

export function sum(values: number[]): number {
  let total = 0;
  for (const value of values) {
    total += value;
  }
  return total;
}

export function label(name: string): string {
  const render = (name: string): string => `<${name}>`;
  return render(name);
}

export function run(task: () => void): void {
  try {
    task();
  } catch (total) {
    throw total;
  }
}

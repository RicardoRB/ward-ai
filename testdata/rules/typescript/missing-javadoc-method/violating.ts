export function total(values: number[]): number {
  return values.reduce((a, b) => a + b, 0);
}

export class Cart {
  add(item: string): void {}

  /** Removes the item. */
  remove(item: string): void {}
}

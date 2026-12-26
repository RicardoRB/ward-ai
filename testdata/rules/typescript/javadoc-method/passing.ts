/**
 * Adds two numbers.
 * @param a first value
 * @param b second value
 * @return the sum
 */
export function add(a: number, b: number): number {
  return a + b;
}

/**
 * Doubles the items.
 * @param items the values
 * @returns the doubled values
 */
export function doubled(items: number[]): number[] {
  return items.map((item) => item * 2);
}

/**
 * Finds the pair.
 * @template T the type
 * @param {T} first - The first value.
 * @returns {Array<{ key: string; count: number }>} The pair.
 */
export function pair<T>(first: T): Array<{ key: string; count: number }> {
  return [first].map(({ key, count }) => ({ key, count }));
}

/**
 * Scales the value.
 */
export function scale(value: number, factor?: number, ...rest: number[]): number {
  return value * (factor ?? 1) + rest.length;
}

/**
 * Builds the label.
 */
export class Label {
  /**
   * Joins the parts.
   */
  join(parts: string[]): string {
    return parts.join(",");
  }
}

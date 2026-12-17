/**
 * Adds two numbers.
 *
 * @param left the first number
 * @param right the second number
 * @returns the sum
 */
export function add(left: number, right: number): number {
  return left + right;
}

/**
 * Keeps a value between two bounds.
 *
 * @param value the value to limit
 * @param min the lower bound
 * @param max the upper bound
 * @returns the value, raised to the minimum or lowered to the maximum
 */
export function clamp(value: number, min: number, max: number): number {
  if (min > max) {
    throw new RangeError("min must not exceed max");
  }
  return Math.min(Math.max(value, min), max);
}

/**
 * Averages a list of numbers.
 *
 * @param values the numbers, at least one
 * @returns the mean
 */
export function average(values: readonly number[]): number {
  if (values.length === 0) {
    throw new RangeError("average needs at least one value");
  }
  return values.reduce((total, value) => total + value, 0) / values.length;
}

/**
 * Adds two numbers.
 * @param a the first number
 * @param b the second number
 * @returns the sum
 * @since 2.0
 * @deprecated use total
 */
export function add(a: number, b: number): number {
  return a + b;
}

/**
 * @template T
 * @remarks kept for older callers
 */
export type Box<T> = { value: T };

// @parm in a line comment
export const note = '/** @retruns in a string */';

/* @parm in a block comment */
export const sum = (a: number, b: number): number => a + b;

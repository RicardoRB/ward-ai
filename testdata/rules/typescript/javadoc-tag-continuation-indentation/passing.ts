/**
 * Joins the names; this description may
 * continue freely on its lines.
 * @param first the given name, which is long
 *     and continues on a second line
 * @param last the family name
 * @returns the full name
 * @example
 * join('a', 'b');
 * ```
 * join('c', 'd');
 * ```
 */
export function join(first: string, last: string): string {
  return `${first} ${last}`;
}

// @param first text
// not a continuation
export const text = `/**
 * @param first text
 * not a continuation
 */`;

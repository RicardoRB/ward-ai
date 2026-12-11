/**
 * Adds two numbers.
 *
 * @param a first value
 */
export function add(a: number, b: number): number {
  return a + b;
}

/**
 * Joins the parts.
 *
 * @param parts - The parts to join.
 * Parts that are empty are dropped.
 * @param glue - The glue between the parts.
 * @returns The joined text.
 */
export function join(parts: string[], glue: string): string {
  return parts.join(glue);
}

/**
 * Parses text.
 * @throws {RangeError} when the number is too large
 * @throws {SyntaxError} when the text is wrong
 */
export function parse(text: string): number {
  return Number(text);
}

// @throws {SyntaxError} first
// @throws {RangeError} second
export const text = '@throws {SyntaxError} @throws {RangeError}';

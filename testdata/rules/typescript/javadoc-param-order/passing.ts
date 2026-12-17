/**
 * Joins two names.
 * @param first the given name
 * @param last the family name
 * @returns the full name
 */
export function fullName(first: string, last: string): string {
  return `${first} ${last}`;
}

/**
 * Greets someone; the second parameter has no tag.
 * @param name the person
 */
export function greet(name: string, loud: boolean): string {
  return loud ? name.toUpperCase() : name;
}

// @param last before @param first, written in a comment
export const text = '@param last the family name @param first the given name';

/**
 * Starts a server.
 * @param {object} [options]
 * @param {boolean} [options.quiet=false] whether to stay quiet
 * @param {string} [options.label] the label
 * @param {number} port the port
 */
export function start(options, port) {
  return [options, port];
}

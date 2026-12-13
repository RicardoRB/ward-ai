/**
 * Joins two names.
 * @param {string} first the given name
 * @param {string} last the family name
 * @returns {string} the full name
 */
export function fullName(first, last) {
  return `${first} ${last}`;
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

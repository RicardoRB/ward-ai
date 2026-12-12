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

/**
 * Greets a person, or a stranger when the name is blank.
 *
 * @param name the name to greet
 * @returns the greeting
 */
export function greeting(name: string): string {
  if (name.trim() === "") {
    return "Hello, stranger";
  }
  return `Hello, ${name.trim()}`;
}

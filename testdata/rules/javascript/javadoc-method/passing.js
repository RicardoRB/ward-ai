/**
 * Adds two numbers.
 * @param a first value
 * @param b second value
 * @return the sum
 */
export function add(a, b) {
  return a + b;
}

/**
 * Logs a note.
 * @param a first value
 */
export function note(a) {
  // return a;
  console.log("return a", a);
}

/**
 * Builds a counter.
 * @param {number} count - Where it starts.
 * @returns {Function} The step function.
 */
export function counter(count) {
  return function step(amount, scale) {
    return count + amount * scale;
  };
}

/**
 * Labels a value.
 * @param {string} [label] - Optional label.
 * @param {number} [size=3] - Optional size.
 */
export function labelled(label, size) {
  console.log(label, size);
}

/**
 * @callback Finished
 * @param {Error} problem
 */
export function afterwards() {
  console.log('done');
}

export class Box {
  /**
   * The width.
   * @type {number}
   */
  get width() {
    return 1;
  }
}

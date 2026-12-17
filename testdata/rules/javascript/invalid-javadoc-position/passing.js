/** Shapes. */
export class Shape {}

/** Computes the area. */
export function area() {
  return 1;
}

const app = {};

/** Starts the app. */
app.start = function start() {
  return 1;
};

/** Stops the app. */
app.stop = () => 2;

export function outer() {
  /** Doubles a number. */
  function twice(value) {
    return value * 2;
  }
  /** The step of the loop. */
  const step = (value) => value + 1;
  return twice(step(1));
}

export function typed(set) {
  /** @type {Set<string>} */
  set.items = new Set();
}

export class Counter {
  /**
   * How many times it ran.
   */
  runs = 0;

  /**
   * Adds one to the runs.
   * @returns the new count
   */
  bump = (): number => ++this.runs;

  /**
   * Runs the callback.
   * @param value what to pass
   */
  callback: (value: number) => void = () => {};
}

export interface Options {
  /**
   * The retry limit, as in "@param limit".
   */
  retries: number;
  // @returns nothing, in a line comment
  label: string;
}

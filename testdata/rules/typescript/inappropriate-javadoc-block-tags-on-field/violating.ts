export class Counter {
  /**
   * How many times it ran.
   * @returns the number of runs
   */
  runs = 0;
}

export interface Options {
  /**
   * The retry limit.
   * @param limit the number
   */
  retries: number;
}

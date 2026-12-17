export class Counter {
  /**
   * How many times it ran, as in "@returns".
   */
  runs = 0;

  /**
   * Adds one to the runs.
   * @returns {number} the new count
   */
  bump = () => ++this.runs;

  // @param value in a line comment
  label = 'text';
}

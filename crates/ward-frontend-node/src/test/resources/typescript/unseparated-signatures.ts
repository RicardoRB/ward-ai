export type Build = {
  /** one value */
  <
    const A extends string,
    B = number,
  >(
    a: A,
  ): B
  /* every value,
     in order */
  <T>(all: T[]): T[]
}

export interface Lock<in Key> {
  hold(key: Key): void
}

export const run =
  (key: string) =>
  <A, E>(work: (key: string) => A, fail: E) =>
    work(key);

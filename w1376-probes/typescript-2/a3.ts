export interface Make<A> {
  <const T extends string>(
    name: T,
  ): Map<T, Set<A>>
  /** second */
  <const N extends number = never>(size: N): Map<N, Set<A>>
}

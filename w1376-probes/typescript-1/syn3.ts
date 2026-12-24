export interface Make<A> {
  <const T extends string>(name: T): Map<T, Set<A>>
  <const N extends number>(size: N): Map<N, Set<A>>
}

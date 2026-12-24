export interface Make<A> {
  <T extends string, O extends object = Partial<Map<T, A>>>(name: T): Map<Set<A>, O>
  <N extends number>(size: N): Map<N, Set<A>>
}

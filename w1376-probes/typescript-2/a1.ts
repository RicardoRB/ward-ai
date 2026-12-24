export interface Lock<in Key> {
  readonly hold: (key: Key) => <A, E>(work: Map<A, E>) => Map<A, E>
}

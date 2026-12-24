export interface Lock<in Key> {
  readonly hold: (key: Key) => void
}

// @flow
const it = {
  [Symbol.asyncIterator](): $AsyncIterator<number, number, void> {
    return this;
  },
  async [KEY](x: number): Promise<void> {},
  *[Symbol.iterator](): Iterator<number> {
    yield 1;
  },
  async *[OTHER](): AsyncGenerator<number, void, void> {},
  named(): number { return 1; },
};
class K {
  [Symbol.iterator](): Iterator<number> {
    return this;
  }
  static [KEY](x: string): string { return x; }
  async [OTHER](): Promise<void> {}
  *[GEN](): Iterator<number> {}
}

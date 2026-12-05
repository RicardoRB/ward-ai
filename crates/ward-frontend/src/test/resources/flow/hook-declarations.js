// @flow
hook useCache<K: interface {}, V>(key: K): V { return get(key); }
export hook useThing(x: number): number {
  return x;
}
export default hook useDefault<T>(value: T) {
  return value;
}
hook useBare() {
  return 1;
}
const hook = 1;
const used = hook + 1;

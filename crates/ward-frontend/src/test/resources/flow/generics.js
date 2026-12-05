// @flow
function identity<T>(value: T): T {
  return value;
}
function bounded<T: Object, U = T>(a: T, b: U): [T, U] {
  return [a, b];
}
const arrow = <T>(value: T): T => value;
const arrowBound = <T: Object>(value: T): T => value;
const asyncArrow = async <T>(value: T): Promise<T> => value;
const result = identity<string>('a');
const instance = new Box<number>(1);
class Box<T> extends Base<T> implements Readable<T> {
  value: T;
  constructor(value: T) {
    super();
    this.value = value;
  }
  map<U>(fn: (T) => U): Box<U> {
    return new Box(fn(this.value));
  }
}
const less = a < b;
const compare = a < b && c > d;

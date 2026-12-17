const limit = 10;

export function sum(values: number[]): number {
  let result = 0;
  for (const value of values) {
    result += value;
  }
  return result > limit ? limit : result;
}

export function pair(first: number): (second: number) => number {
  return (second) => first + second;
}

export function each(first: number[], second: number[]): void {
  for (const item of first) {
    void item;
  }
  for (const item of second) {
    void item;
  }
}

export function later(): number {
  const sample = 1;
  return sample + limit;
}

type Shape = { size: number };
type Maker = (size: number) => Shape;

// const limit = 20; inside a comment is not a declaration
const text = 'const limit = 20;';
export { text, type Maker };

class Holder<Value> {
  static create<Value>(item: Value): Value {
    return item;
  }
  read(): Value | undefined {
    return undefined;
  }
}
type Inner<T> = T extends Box<infer Item>
  ? Item[]
  : T extends List<infer Item>
    ? Item
    : never;

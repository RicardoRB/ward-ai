/* global total */
total = Math.max(1, 2);

type Box<T> = {value: T};
export type Shortcut = {
  <Schema extends Box<number>>(schema: Schema): Box<Schema['value']>;
};
export type Wrapped<T extends Box<string> | string = string> = Promise<T> & {tag: T};
export const shortcut = <T>(input: Promise<T>, kind?: Shortcut): Wrapped<string> & T => input as never;

export const codes: ReadonlySet<number> = new Set([301, 302]);

export function describeAll(rows: Array<[string, number]>, stream: ReadableStream) {
  for (const [name, count] of rows) {
    console.log(name, count, stream);
  }

  for (let [index, row] of rows.entries()) {
    console.log(index, row);
  }
}

export type Inner<T> = T extends Box<infer Value> ? Value : never;
export const marker: unique symbol = Symbol('marker');

export type Keep<O> = {[Key in keyof O as Key extends 'a' ? Key : never]: O[Key]};
export type Same<O> = {[K in keyof O]: O[K]};

export async function loadLater() {
  const lru = (await import('quick-lru')).default;
  const {Readable: readable} = await import('node:stream');
  return [lru, readable, import.meta.url];
}
export type Loaders = {
  parse: typeof import("./sums").fade;
  kind: import("./sums").Kind;
  generic: import("./sums").Box<string>;
  nested: typeof import("./sums").a.b;
};

interface Holder<T> {
  item: T;
}
declare var Holder: {
  new <T = unknown>(item?: T): Holder<T>;
};
export interface Maker {
  new <T>(value: T): Holder<T>;
  <U>(value: U): U;
}
export type Params<F> = F extends (...args: infer A) => infer Out ? [A, Out] : never;
export type Built<F> = F extends new (...args: infer P) => infer Inst ? [P, Inst] : never;
export type Deep<F> = F extends (first: infer Head) => infer Rest
  ? Rest extends (second: infer Tail) => infer Last
    ? [Head, Tail, Last]
    : Head
  : never;
declare module "virtual:things" {
  let counter: number;
  function inner(): void;
  export { inner as run, counter };
}
declare global {
  function helper(): void;
  export { helper };
}

type Wrap<A> = { inner: A };
export interface Builder<Shape extends object, out Tag = unknown, in Sink = unknown> {
  extend<U extends object>(shape: U): Builder<Shape & U>;
  pick<M extends keyof Shape>(
    mask: M & Record<Exclude<keyof M, keyof Shape>, never>
  ): Builder<Pick<Shape, Extract<keyof Shape, keyof M>>>;
  partial(): Builder<{
    -readonly [k in keyof Shape]: k extends keyof Shape ? Wrap<Shape[k]> : Shape[k];
  }>;
}
export function union<const T extends readonly string[]>(options: T, extra?: T): Wrap<T> {
  return { inner: options };
}
export class Holder2<const Parts extends readonly unknown[]> {
  constructor(readonly parts: Parts) {}
}
export function pair<in out A, const B extends A>(left: A, right: B): [A, B] {
  return [left, right];
}

// @ts-expect-error the runtime adds this global
const pair = new WebSocketPair();
export type Child = React.ReactElement;
export { pair };

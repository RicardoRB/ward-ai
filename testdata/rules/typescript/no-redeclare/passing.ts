var a = 1;
function f() {}
function g(p) {
  var q = p;
  return q;
}
{
  let b = 1;
}
interface Merged {
  a: number;
}
interface Merged {
  b: number;
}
function overloaded(a: number): void;
function overloaded(a: string): void;
function overloaded(a: unknown) {}
namespace Space {
  export const x = 1;
}
namespace Space {
  export const y = 2;
}
function Space2() {}
namespace Space2 {}
class Box {}
interface Box {
  size: number;
}
enum Color {
  Red,
}
namespace Color {
  export const count = 1;
}

export const storeA = {
  set(key: string, entry: unknown) {
    return [key, entry];
  },
};
export const storeB = {
  set(key: string, entry: unknown) {
    return [key, entry];
  },
};
export const first = <T>(item: T) => item;
export const second = <T>(item: T) => item;

export class Cache {
  constructor({
    store = new Map<string, number>(),
    lookup = fetchLookup,
  }: {store?: Map<string, number>; lookup?: () => void} = {}) {
    this.store = store;
    this.lookup = lookup;
  }
}

export class Overloads {
  on(a: string): number;
  on(a: number): string;
  on(a: string | number): number | string {
    return a;
  }
}
export interface Listener {
  on(a: string): number;
  on(a: number): string;
}
export class B { on(a: string): number; on(a: number): string; on(a: string | number): number | string { return a; } }

class Plain {
  on(a: string): number;
  on(a: number): string;
  on(a: string | number): number | string {
    return a;
  }
  static make(a: string): number;
  static make(a: number): string;
  static make(a: string | number): number | string {
    return a;
  }
  constructor(a: string);
  constructor(a: number);
  constructor(a: string | number) {}
}

export class Emitter<T> {
  on(event: 'open', listener: (value: T) => void): this;
  on(event: 'close', listener: (code: number) => void): this;
  on(event: string, listener: (...args: any[]) => void): this {
    return this;
  }
  get(key?: string): T | undefined;
  get(key: number, fallback?: T): T;
  get(key?: string | number, fallback?: T) {
    return fallback;
  }
  public async load(id: string): Promise<T>;
  public async load(id: number): Promise<T>;
  public async load(id: string | number): Promise<T> {
    return null as T;
  }
}
export default class {
  open(a: string): void;
  open(a: number): void;
  open(a: string | number) {}
}
function wrap() {
  return class {
    open(a: string): void;
    open(a: number): void;
    open(a: string | number) {}
  };
}
const Token = 1;
type Token = number;
export interface Shape { a: number }
export const Shape = { a: 1 };
export const INVALID: unique symbol = Symbol();
export type INVALID = typeof INVALID;

export const handler = () =>
  async function handler(request: number) {
    let handler = request;
    return handler;
  };
export const build = () => {
  return function build() {
    const build = 1;
    return build;
  };
};

class A {
  foo() {}
  static foo() {}
  get x() { return 1; }
  set x(v) {}
  static get y() { return 1; }
  static set y(v) {}
}

class Overloaded {
  f(x: string): void;
  f(x: number): void;
  f(x: string | number) {}
  static g(x: string): void;
  static g(x: number): void;
  static g(x: string | number) {}
  g(x: boolean): void;
  g(x: string | boolean) {}
}
class Factory {
  static create(): Factory { return new Factory(); }
  create(): Factory { return new Factory(); }
  public static async build(): Promise<Factory> { return new Factory(); }
  public async build(): Promise<Factory> { return new Factory(); }
  static readonly kind = "a";
  readonly kind = "b";
}
class Nested {
  static make(): number { return 1; }
  make(): number {
    class Inner { static seed = 1; }
    return Inner.seed;
  }
}

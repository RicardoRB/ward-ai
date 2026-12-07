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

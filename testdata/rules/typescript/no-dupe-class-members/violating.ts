class A {
  foo() {}
  foo() {}
  get x() { return 1; }
  set x(v) {}
  static s() {}
  static s() {}
  get y() {}
  get y() {}
}

class Overloaded {
  f(x: string): void;
  f(x: string | number) {}
  f(x: number) {}
}

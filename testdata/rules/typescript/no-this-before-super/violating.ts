class A extends B {
  constructor() {
    this.x = 1;
    super();
  }
}
class C extends D {
  constructor() {
    super.foo();
    super();
  }
}
class F extends G {
  constructor(a: number) {
    this.x = 1, super(a);
  }
}

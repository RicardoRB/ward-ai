class A extends B {
  constructor() {
    this.x = 1;
  }
}
class C extends D {
  constructor() {
    super();
  }
}
class E extends F {
  constructor(c: boolean) {
    if (c) {
      super();
    }
  }
}
class G extends H {
  constructor() {
    super();
    super();
  }
}
class Empty extends Error {
  constructor() {}
}
class WithBody extends Error {
  constructor(a: string) {
    this.a = a;
  }
}

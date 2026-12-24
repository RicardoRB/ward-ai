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
class Early extends Set {
  constructor(item) {
    super.add(item);
    super();
  }
}
class Reads extends Set {
  constructor(key) {
    super[key](this.size);
    super();
  }
}

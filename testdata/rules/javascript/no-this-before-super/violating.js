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
  constructor(a) {
    this.x = 1, super(a);
  }
}
class H extends I {
  constructor(a) {
    super(this.y), this.z = a;
  }
}
class J extends K {
  constructor(a) {
    a ? super() : this.w = 1;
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

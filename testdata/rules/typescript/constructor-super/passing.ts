class A {
  constructor() {
    this.x = 1;
  }
}
class C extends D {
  constructor() {
    super();
  }
}
declare class Failure extends Error {
  constructor(reason?: string);
}
declare module "virtual:things" {
  class Inner extends Error {
    constructor(reason?: string);
  }
}
declare global {
  class Shared extends Error {
    constructor();
  }
}
class Overloaded extends Error {
  constructor(a: string);
  constructor(a: number);
  constructor(a: string | number) {
    super(String(a));
  }
}
class Loud extends Set {
  constructor(items) {
    super();
    for (const item of items) super.add(item);
    super[kind](items);
    super.a.b();
    (super.add(1), this.ready = true);
  }
}
class Generic extends Base {
  constructor() {
    super<string>();
    super.add(1);
  }
}

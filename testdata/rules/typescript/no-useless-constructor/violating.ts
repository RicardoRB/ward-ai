export class Base {
  constructor() {}
}
export class Child extends Base {
  constructor(value: number) {
    super(value);
  }
}
export class Rest extends Base {
  constructor(...args: number[]) {
    super(...args);
  }
}
export class Written {
  public constructor() {}
}
export class Plain extends Base {
  constructor() {
    super();
  }
}
class Open {
  constructor(value: number) {
    log(value);
  }
}
export class Again extends Open {
  public constructor(value: number) {
    super(value);
  }
}
class Implicit {}
class Deeper extends Implicit {}
export class Last extends Deeper {
  public constructor() {
    super();
  }
}
class OpenParent {
  constructor(id: number) {}
}
export class Again extends OpenParent {
  constructor(id: number) { super(id); }
}
export function openInside() {
  class LocalParent {
    constructor(id: number) {}
  }
  class LocalChild extends LocalParent {
    public constructor(id: number) { super(id); }
  }
  return LocalChild;
}

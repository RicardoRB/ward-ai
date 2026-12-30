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

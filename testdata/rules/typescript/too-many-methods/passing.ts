class Ten {
  run1(): number {
    const value = 1;
    return value * 2;
  }
  run2(): number {
    const value = 2;
    return value * 2;
  }
  run3(): number {
    const value = 3;
    return value * 2;
  }
  run4(): number {
    const value = 4;
    return value * 2;
  }
  run5(): number {
    const value = 5;
    return value * 2;
  }
  run6(): number {
    const value = 6;
    return value * 2;
  }
  run7(): number {
    const value = 7;
    return value * 2;
  }
  run8(): number {
    const value = 8;
    return value * 2;
  }
  run9(): number {
    const value = 9;
    return value * 2;
  }
  run10(): number {
    const value = 10;
    return value * 2;
  }
}

class WithAccessors {
  run1(): number {
    const value = 1;
    return value * 2;
  }
  run2(): number {
    const value = 2;
    return value * 2;
  }
  run3(): number {
    const value = 3;
    return value * 2;
  }
  run4(): number {
    const value = 4;
    return value * 2;
  }
  run5(): number {
    const value = 5;
    return value * 2;
  }
  run6(): number {
    const value = 6;
    return value * 2;
  }
  run7(): number {
    const value = 7;
    return value * 2;
  }
  run8(): number {
    const value = 8;
    return value * 2;
  }
  run9(): number {
    const value = 9;
    return value * 2;
  }
  run10(): number {
    const value = 10;
    return value * 2;
  }
  get field1() {
    return 1;
  }
  set field1(value) {}
  get field2() {
    return 2;
  }
  set field2(value) {}
  get field3() {
    return 3;
  }
  set field3(value) {}
  get field4() {
    return 4;
  }
  set field4(value) {}
  getName() {
    return 'n';
  }
  isReady() {
    return true;
  }
  setName(name) {
    this.name = name;
  }
  constructor() {}
}

class Split {
  run1(): number {
    const value = 1;
    return value * 2;
  }
  run2(): number {
    const value = 2;
    return value * 2;
  }
  run3(): number {
    const value = 3;
    return value * 2;
  }
  run4(): number {
    const value = 4;
    return value * 2;
  }
  run5(): number {
    const value = 5;
    return value * 2;
  }
  run6(): number {
    const value = 6;
    return value * 2;
  }
  inner = class {
    inner1(): number {
      const value = 1;
      return value * 2;
    }
    inner2(): number {
      const value = 2;
      return value * 2;
    }
    inner3(): number {
      const value = 3;
      return value * 2;
    }
    inner4(): number {
      const value = 4;
      return value * 2;
    }
    inner5(): number {
      const value = 5;
      return value * 2;
    }
    inner6(): number {
      const value = 6;
      return value * 2;
    }
  };
}

const literal = {
  method1() {
    const value = 1;
    return value;
  },
  method2() {
    const value = 2;
    return value;
  },
  method3() {
    const value = 3;
    return value;
  },
  method4() {
    const value = 4;
    return value;
  },
  method5() {
    const value = 5;
    return value;
  },
  method6() {
    const value = 6;
    return value;
  },
  method7() {
    const value = 7;
    return value;
  },
  method8() {
    const value = 8;
    return value;
  },
  method9() {
    const value = 9;
    return value;
  },
  method10() {
    const value = 10;
    return value;
  },
  method11() {
    const value = 11;
    return value;
  },
  method12() {
    const value = 12;
    return value;
  },
  method13() {
    const value = 13;
    return value;
  },
  method14() {
    const value = 14;
    return value;
  },
};

// a class with eleven methods in a comment is not reported
const text = "class Many { a() {} b() {} }";

abstract class Abstract {
  abstract step1(): void;
  abstract step2(): void;
  abstract step3(): void;
  abstract step4(): void;
  abstract step5(): void;
  abstract step6(): void;
  abstract step7(): void;
  abstract step8(): void;
  abstract step9(): void;
  abstract step10(): void;
  abstract step11(): void;
  abstract step12(): void;
  abstract step13(): void;
  abstract step14(): void;
  run1(): number {
    const value = 1;
    return value * 2;
  }
  run2(): number {
    const value = 2;
    return value * 2;
  }
  run3(): number {
    const value = 3;
    return value * 2;
  }
  run4(): number {
    const value = 4;
    return value * 2;
  }
  run5(): number {
    const value = 5;
    return value * 2;
  }
  run6(): number {
    const value = 6;
    return value * 2;
  }
  run7(): number {
    const value = 7;
    return value * 2;
  }
  run8(): number {
    const value = 8;
    return value * 2;
  }
  run9(): number {
    const value = 9;
    return value * 2;
  }
  run10(): number {
    const value = 10;
    return value * 2;
  }
}

class Overloads {
  pick(a: number): number;
  pick(a: string): string;
  pick(a: any): any {
    const value = a;
    return value;
  }
  run1(): number {
    const value = 1;
    return value * 2;
  }
  run2(): number {
    const value = 2;
    return value * 2;
  }
  run3(): number {
    const value = 3;
    return value * 2;
  }
  run4(): number {
    const value = 4;
    return value * 2;
  }
  run5(): number {
    const value = 5;
    return value * 2;
  }
  run6(): number {
    const value = 6;
    return value * 2;
  }
  run7(): number {
    const value = 7;
    return value * 2;
  }
  run8(): number {
    const value = 8;
    return value * 2;
  }
  static make(): void;
  static make(a?: number): void {
    const value = a;
    console.log(value);
  }
}

class Arrows {
  handler1 = (): number => {
    const value = 1;
    return value;
  };
  handler2 = (): number => {
    const value = 2;
    return value;
  };
  handler3 = (): number => {
    const value = 3;
    return value;
  };
  handler4 = (): number => {
    const value = 4;
    return value;
  };
  handler5 = (): number => {
    const value = 5;
    return value;
  };
  handler6 = (): number => {
    const value = 6;
    return value;
  };
  handler7 = (): number => {
    const value = 7;
    return value;
  };
  handler8 = (): number => {
    const value = 8;
    return value;
  };
  handler9 = (): number => {
    const value = 9;
    return value;
  };
  handler10 = (): number => {
    const value = 10;
    return value;
  };
  handler11 = (): number => {
    const value = 11;
    return value;
  };
  handler12 = (): number => {
    const value = 12;
    return value;
  };
  handler13 = (): number => {
    const value = 13;
    return value;
  };
  handler14 = (): number => {
    const value = 14;
    return value;
  };
}

declare class Ambient {
  call1(): void;
  call2(): void;
  call3(): void;
  call4(): void;
  call5(): void;
  call6(): void;
  call7(): void;
  call8(): void;
  call9(): void;
  call10(): void;
  call11(): void;
  call12(): void;
  call13(): void;
  call14(): void;
}
interface Shape {
  edge1(): void;
  edge2(): void;
  edge3(): void;
  edge4(): void;
  edge5(): void;
  edge6(): void;
  edge7(): void;
  edge8(): void;
  edge9(): void;
  edge10(): void;
  edge11(): void;
  edge12(): void;
  edge13(): void;
  edge14(): void;
}

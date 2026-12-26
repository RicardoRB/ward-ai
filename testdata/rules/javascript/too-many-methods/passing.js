class Ten {
  run1() {
    const value = 1;
    return value * 2;
  }
  run2() {
    const value = 2;
    return value * 2;
  }
  run3() {
    const value = 3;
    return value * 2;
  }
  run4() {
    const value = 4;
    return value * 2;
  }
  run5() {
    const value = 5;
    return value * 2;
  }
  run6() {
    const value = 6;
    return value * 2;
  }
  run7() {
    const value = 7;
    return value * 2;
  }
  run8() {
    const value = 8;
    return value * 2;
  }
  run9() {
    const value = 9;
    return value * 2;
  }
  run10() {
    const value = 10;
    return value * 2;
  }
}

class WithAccessors {
  run1() {
    const value = 1;
    return value * 2;
  }
  run2() {
    const value = 2;
    return value * 2;
  }
  run3() {
    const value = 3;
    return value * 2;
  }
  run4() {
    const value = 4;
    return value * 2;
  }
  run5() {
    const value = 5;
    return value * 2;
  }
  run6() {
    const value = 6;
    return value * 2;
  }
  run7() {
    const value = 7;
    return value * 2;
  }
  run8() {
    const value = 8;
    return value * 2;
  }
  run9() {
    const value = 9;
    return value * 2;
  }
  run10() {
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
  run1() {
    const value = 1;
    return value * 2;
  }
  run2() {
    const value = 2;
    return value * 2;
  }
  run3() {
    const value = 3;
    return value * 2;
  }
  run4() {
    const value = 4;
    return value * 2;
  }
  run5() {
    const value = 5;
    return value * 2;
  }
  run6() {
    const value = 6;
    return value * 2;
  }
  inner = class {
    inner1() {
      const value = 1;
      return value * 2;
    }
    inner2() {
      const value = 2;
      return value * 2;
    }
    inner3() {
      const value = 3;
      return value * 2;
    }
    inner4() {
      const value = 4;
      return value * 2;
    }
    inner5() {
      const value = 5;
      return value * 2;
    }
    inner6() {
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

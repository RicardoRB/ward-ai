final class Check {
  boolean test(int i) {
    return i == 5L;
  }

  boolean magic(int i) {
    return i == 0xCAFEBABE;
  }

  boolean top(int i) {
    return i == 0x80000000;
  }

  boolean octal(int i) {
    return i != 037777777777;
  }

  boolean binary(int i) {
    return i == 0b10000000_00000000_00000000_00000000;
  }

  boolean negated(int i) {
    return i >= -0x80000000;
  }
}

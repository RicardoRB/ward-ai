class Violating {
  Violating() {}
  void method() {}
  Violating(int a) {}
}

class SplitByEnum {
  SplitByEnum() {}

  enum Mode {
    Fast, Slow;

    Mode() {}
  }

  SplitByEnum(int a) {}

  void method() {}

  SplitByEnum(int a, int b) {}
}

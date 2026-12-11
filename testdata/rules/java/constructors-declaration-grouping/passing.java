class Passing {
  Passing() {}
  Passing(int a) {}

  void method() {}
}

class WithNestedTypes {
  WithNestedTypes() {}
  WithNestedTypes(int a) {}

  void method() {}

  enum Mode {
    Fast("f"), Slow("s");

    final String code;

    Mode(String code) {
      this.code = code;
    }
  }

  record Pair(int left, int right) {
    Pair {
      if (left < 0) throw new IllegalArgumentException();
    }
  }
}

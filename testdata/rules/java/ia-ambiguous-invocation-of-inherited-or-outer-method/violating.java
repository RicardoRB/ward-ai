class Outer {
  void run(int n) {}

  class Inner extends Base {
    void go() {
      run(1);
    }
  }
}

class Base {
  void run(int n) {}
}

class StaticOuter {
  static void run(int n) {}

  static class Nested extends Base {
    void go() {
      run(1);
    }
  }
}

class Unextended extends Base {
  void run(int n) {}

  class Sibling extends Base {
    void go() {
      run(1);
    }
  }
}

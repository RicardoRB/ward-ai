class Dispatch {
  void run(int x) {
    switch (x) {
      case 1:
        foo();
        break;
      case 2:
        Runnable action = x > 5 ? this::foo : this::bar;
        Runnable other = x > 6 ? Dispatch::baz : this::bar;
        action.run();
        other.run();
        break;
      default:
        break;
    }
  }

  void bar() {}

  static void baz() {}

  void foo() {}
}

final class QuotedJavaNonCaseLabelInSwitch {
  // case 1:
  private String quoted = "case 1:";
}

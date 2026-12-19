@FunctionalInterface
interface Greeter {
  void greet();
}

interface Named extends Runnable {
  void name();
}

final class Factories {
  private Factories() {}

  /* default */ @Deprecated
  static Greeter greeter() {
    return () -> {};
  }
}
